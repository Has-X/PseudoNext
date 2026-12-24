//! Each point counts matches independently, across calls to the same line.
use super::{Session, debug_error, logpoint::Template};
use pszkod_core::debug::{Condition, Live, compile_condition};
use serde_json::{Value, json};
use std::collections::{BTreeMap, VecDeque};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Count {
    At(u64),
    From(u64),
    After(u64),
    Before(u64),
    Through(u64),
    Every(u64),
    Except(u64),
}
impl Count {
    fn parse(text: &str) -> Option<Self> {
        let text = text.trim();
        let split = text.find(|c: char| c.is_ascii_digit())?;
        let digits = &text[split..];
        if !digits.bytes().all(|c| c.is_ascii_digit()) {
            return None;
        }
        let n = digits.parse::<u64>().ok().filter(|x| *x > 0)?;
        Some(match text[..split].trim() {
            "" | "=" | "==" => Self::At(n),
            ">=" => Self::From(n),
            ">" => Self::After(n),
            "<=" => Self::Through(n),
            "<" => Self::Before(n),
            "%" => Self::Every(n),
            "!=" | "<>" => Self::Except(n),
            _ => return None,
        })
    }
    fn matches(self, hits: u64) -> bool {
        match self {
            Self::At(n) => hits == n,
            Self::From(n) => hits >= n,
            Self::After(n) => hits > n,
            Self::Through(n) => hits <= n,
            Self::Before(n) => hits < n,
            Self::Every(n) => hits.is_multiple_of(n),
            Self::Except(n) => hits != n,
        }
    }
}

#[derive(Clone, PartialEq, Eq, PartialOrd, Ord)]
struct Spec {
    line: usize,
    condition: String,
    count: Option<Count>,
    log: Option<String>,
}
struct Point {
    id: usize,
    spec: Spec,
    hits: u64,
    condition: Option<Condition>,
    log: Option<Template>,
}

#[derive(Default)]
pub(super) struct Breakpoints(BTreeMap<usize, Vec<Point>>);
#[derive(Default)]
pub(super) struct Hit {
    pub ids: Vec<usize>,
    pub error: Option<String>,
    pub logs: Vec<String>,
}
impl Breakpoints {
    pub(super) fn test(&mut self, line: usize, live: &mut Live<'_>, hu: bool) -> Hit {
        let mut hit = Hit::default();
        let Some(points) = self.0.get_mut(&line) else {
            return hit;
        };
        for point in points {
            if let Some(condition) = &point.condition {
                match live.test(condition) {
                    Ok(false) => continue,
                    Ok(true) => (),
                    Err(e) => {
                        let label = if hu {
                            "Hibás töréspontfeltétel"
                        } else {
                            "Breakpoint condition error"
                        };
                        let msg =
                            format!("{label} ({}): {}", point.spec.condition, debug_error(e, hu));
                        if point.log.is_some() {
                            hit.logs.push(msg);
                        } else {
                            hit.error.get_or_insert(msg);
                            hit.ids.push(point.id);
                        }
                        continue;
                    }
                }
            }
            point.hits += 1;
            if point
                .spec
                .count
                .is_some_and(|rule| !rule.matches(point.hits))
            {
                continue;
            }
            if let Some(log) = &point.log {
                hit.logs.push(log.render(live, hu));
            } else {
                hit.ids.push(point.id);
            }
        }
        hit
    }
}
impl Session {
    fn spec(&self, item: &Value, line: usize) -> Result<Spec, String> {
        if !self.lines.contains(&line) {
            return Err(self.msg(
                "Ezen a soron nincs végrehajtható utasítás",
                "No executable statement on this line",
            ));
        }
        let field = |key: &str| match &item[key] {
            Value::Null => Ok(""),
            Value::String(s) => Ok(s.trim()),
            _ => Err(format!(
                "{key}: {}",
                self.msg("Szöveget vártam", "Expected a string")
            )),
        };
        let condition = field("condition")?.into();
        let count = match field("hitCondition")? {
            "" => None,
            text => Some(Count::parse(text).ok_or_else(|| {
                self.msg(
                    "Hibás találatszám. Példák: 3, >= 2, % 5",
                    "Invalid hit count. Examples: 3, >= 2, % 5",
                )
            })?),
        };
        let log = if item["logMessage"].is_null() {
            None
        } else {
            if field("logMessage")?.is_empty() {
                return Err(self.msg("Üres naplóüzenet", "Empty log message"));
            }
            Some(item["logMessage"].as_str().unwrap().to_owned())
        };
        Ok(Spec {
            line,
            condition,
            count,
            log,
        })
    }
    fn point(&mut self, spec: Spec) -> Result<Point, String> {
        let program = &self.launch.as_ref().unwrap().program;
        let condition = if spec.condition.is_empty() {
            None
        } else {
            Some(
                compile_condition(program, spec.line, &spec.condition)
                    .map_err(|e| debug_error(e, self.hu))?,
            )
        };
        let log = spec
            .log
            .as_deref()
            .map(|message| Template::compile(program, spec.line, message, self.hu))
            .transpose()?;
        let id = self.next_id;
        self.next_id += 1;
        Ok(Point {
            id,
            spec,
            hits: 0,
            condition,
            log,
        })
    }
    pub(super) fn set_breakpoints(&mut self, a: &Value) -> Result<Value, String> {
        let requested: &[Value] = match (&a["breakpoints"], &a["lines"]) {
            (Value::Array(v), _) | (Value::Null, Value::Array(v)) => v,
            (Value::Null, Value::Null) => &[],
            _ => return Err(self.msg("Hibás töréspontlista", "Invalid breakpoint list")),
        };
        if !self.same_source(a) {
            let err = json!({"verified":false,"message":self.msg("Másik forrásfájl","Different source file")});
            return Ok(json!({"breakpoints":vec![err;requested.len()]}));
        }
        // Clients resend the complete list for every edit. Reuse unchanged
        // points in order, even when there are duplicates on a single line.
        let mut old: BTreeMap<Spec, VecDeque<Point>> = BTreeMap::new();
        for p in std::mem::take(&mut self.breaks.0).into_values().flatten() {
            old.entry(p.spec.clone()).or_default().push_back(p);
        }
        let mut result = vec![];
        for item in requested {
            let original = if item.is_object() {
                &item["line"]
            } else {
                item
            };
            let line = self.line(original).unwrap_or(0);
            let point = self.spec(item, line).and_then(|spec| {
                if let Some(point) = old.get_mut(&spec).and_then(VecDeque::pop_front) {
                    Ok(point)
                } else {
                    self.point(spec)
                }
            });
            match point {
                Ok(point) => {
                    result.push(json!({"verified":true,"id":point.id,"line":original}));
                    self.breaks.0.entry(line).or_default().push(point);
                }
                Err(message) => result.push(json!({"verified":false,"message":message})),
            }
        }
        Ok(json!({"breakpoints":result}))
    }
}

#[cfg(test)]
mod tests {
    use super::Count;
    #[test]
    fn count_syntax() {
        for (text, expected) in [
            ("2", vec![2]),
            ("== 2", vec![2]),
            (">=2", vec![2, 3, 4]),
            ("> 2", vec![3, 4]),
            ("<=2", vec![1, 2]),
            ("< 2", vec![1]),
            ("% 2", vec![2, 4]),
            ("!=2", vec![1, 3, 4]),
        ] {
            let rule = Count::parse(text).unwrap();
            assert_eq!(
                (1..=4).filter(|n| rule.matches(*n)).collect::<Vec<_>>(),
                expected
            );
        }
        for text in [
            "0",
            "%0",
            "-1",
            "2.1",
            "1 2",
            "18446744073709551616",
            "=+1",
            "2x",
            "%",
        ] {
            assert!(Count::parse(text).is_none());
        }
    }
}
