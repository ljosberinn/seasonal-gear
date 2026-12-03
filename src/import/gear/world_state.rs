//! Evaluates the binary `WorldStateExpression.Expression` blob. Layout follows TrinityCore's
//! `ConditionMgr::IsMeetingWorldStateExpression`; only function 38 ("TimeEvent passed") is
//! supported because it is the only one journal loot gates use.

const FUNCTION_TIME_EVENT_PASSED: i64 = 38;
const COMPARISON_EQUAL: u8 = 1;

struct Expression<'a, F> {
    bytes: Vec<u8>,
    offset: usize,
    time_event_passed: &'a mut F,
    /// Lets other functions, which are server-side, read as 0 instead of failing.
    lenient: bool,
    /// The TimeEvent the last function call asked about.
    time_event: Option<i64>,
    /// `TimeEvent passed == 0 | 1` comparisons, as (TimeEvent, whether it must have passed).
    gates: Vec<(i64, bool)>,
}

pub fn evaluate(hex: &str, mut time_event_passed: impl FnMut(i64) -> bool) -> laravel::Result<bool> {
    Expression::new(hex, &mut time_event_passed, false)?.run()
}

/// The TimeEvents an expression compares as passed or not, such as a journal condition's season
/// window. Other functions are skipped.
pub fn time_event_gates(hex: &str) -> laravel::Result<Vec<(i64, bool)>> {
    let mut passed = |_| false;
    let mut expression = Expression::new(hex, &mut passed, true)?;
    expression.run()?;

    Ok(expression.gates)
}

impl<'a, F: FnMut(i64) -> bool> Expression<'a, F> {
    fn new(hex: &str, time_event_passed: &'a mut F, lenient: bool) -> laravel::Result<Self> {
        let bytes = (0..hex.len() / 2)
            .map(|index| u8::from_str_radix(hex.get(index * 2..index * 2 + 2).unwrap_or("00"), 16))
            .collect::<Result<_, _>>()
            .map_err(|_| laravel::Error::msg(format!("World state expression {hex} isn't hex")))?;

        Ok(Self {
            bytes,
            offset: 0,
            time_event_passed,
            lenient,
            time_event: None,
            gates: Vec::new(),
        })
    }
}

impl<F: FnMut(i64) -> bool> Expression<'_, F> {
    fn run(&mut self) -> laravel::Result<bool> {
        if self.u8() == 0 {
            return Ok(true);
        }

        let mut result = self.relational_operation()?;

        while self.offset < self.bytes.len() {
            let logic = self.u8();

            if logic == 0 {
                break;
            }

            let right = self.relational_operation()?;

            result = match logic {
                1 => result && right,
                2 => result || right,
                3 => result != right,
                _ => return Err(laravel::Error::msg(format!("Unknown logic operator {logic}"))),
            };
        }

        Ok(result)
    }

    fn relational_operation(&mut self) -> laravel::Result<bool> {
        self.time_event = None;
        let left = self.value()?;
        let time_event = self.time_event.take();
        let comparison = self.u8();

        if comparison == 0 {
            return Ok(left != 0);
        }

        let right = self.value()?;

        if let Some(time_event) = time_event
            && comparison == COMPARISON_EQUAL
            && self.time_event.is_none()
        {
            self.gates.push((time_event, right != 0));
        }

        Ok(match comparison {
            1 => left == right,
            2 => left != right,
            3 => left < right,
            4 => left <= right,
            5 => left > right,
            6 => left >= right,
            _ => return Err(laravel::Error::msg(format!("Unknown comparison {comparison}"))),
        })
    }

    fn value(&mut self) -> laravel::Result<i64> {
        let left = self.single()?;
        let operator = self.u8();

        if operator == 0 {
            return Ok(left);
        }

        // arithmetic on a TimeEvent result isn't a plain gate
        self.time_event = None;
        let right = self.single()?;

        Ok(match operator {
            1 => left + right,
            2 => left - right,
            3 => left * right,
            4 => left.checked_div(right).unwrap_or(0),
            5 => left.checked_rem(right).unwrap_or(0),
            _ => return Err(laravel::Error::msg(format!("Unknown arithmetic operator {operator}"))),
        })
    }

    fn single(&mut self) -> laravel::Result<i64> {
        match self.u8() {
            1 => Ok(self.i32()),
            2 => {
                self.i32();

                // World state values are server-side; journal gates never use them.
                Ok(0)
            }
            3 => {
                let function = self.i32();
                let argument = self.single()?;
                self.single()?;

                if function != FUNCTION_TIME_EVENT_PASSED {
                    if self.lenient {
                        self.time_event = None;

                        return Ok(0);
                    }

                    return Err(laravel::Error::msg(format!(
                        "Unsupported world state function {function}"
                    )));
                }

                self.time_event = Some(argument);

                Ok(i64::from((self.time_event_passed)(argument)))
            }
            _ => Ok(0),
        }
    }

    fn u8(&mut self) -> u8 {
        let byte = self.bytes.get(self.offset).copied().unwrap_or(0);
        self.offset += 1;

        byte
    }

    fn i32(&mut self) -> i64 {
        let mut bytes = [0; 4];

        for (index, byte) in bytes.iter_mut().enumerate() {
            *byte = self.bytes.get(self.offset + index).copied().unwrap_or(0);
        }

        self.offset += 4;

        i64::from(i32::from_le_bytes(bytes))
    }
}

#[cfg(test)]
mod tests {
    use super::{evaluate, time_event_gates};

    #[test]
    fn reads_the_time_event_gates_of_a_journal_condition() {
        // 12.2's Season 3 journal condition 54390: TE(2771) == 1 OR F22(44171) == 1
        assert_eq!(
            time_event_gates("01032600000001D30A0000000001010100000000020316000000018BAC000000000101010000000000")
                .unwrap(),
            [(2771, true)]
        );
        // 50899 TE(1525) == 1 AND TE(1552) == 0
        assert_eq!(
            time_event_gates("01032600000001F5050000000001010100000000010326000000011006000000000101000000000000")
                .unwrap(),
            [(1525, true), (1552, false)]
        );
    }

    #[test]
    fn fails_on_server_side_functions_when_evaluating() {
        assert!(
            evaluate(
                "01032600000001D30A0000000001010100000000020316000000018BAC000000000101010000000000",
                |_| true
            )
            .is_err()
        );
    }

    /// Real expressions from 12.1.5, evaluated inside the Season 2 window (TE 1552 until TE 2771).
    #[test]
    fn evaluates_time_event_gates() {
        let gates = [
            // 52104 TE(2771) == 0, S2 legacy remakes
            ("01032600000001D30A000000000101000000000000", true),
            // 52105 TE(2771) == 1, originals after S2
            ("01032600000001D30A000000000101010000000000", false),
            // 50187 TE(1552) == 1
            ("010326000000011006000000000101010000000000", true),
            // 50188 TE(1552) == 0
            ("010326000000011006000000000101000000000000", false),
            // 50899 TE(1525) == 1 AND TE(1552) == 0, S1 only
            (
                "01032600000001F5050000000001010100000000010326000000011006000000000101000000000000",
                false,
            ),
            // 51455 TE(1867) == 1 AND TE(2771) == 0
            (
                "010326000000014B07000000000101010000000001032600000001D30A000000000101000000000000",
                true,
            ),
        ];

        for (expression, expected) in gates {
            assert_eq!(
                evaluate(expression, |time_event| time_event < 2771).unwrap(),
                expected,
                "{expression}"
            );
        }
    }

    #[test]
    fn disabled_expression_always_passes() {
        assert!(evaluate("00", |_| false).unwrap());
    }

    #[test]
    fn passes_time_event_id_to_callback() {
        let mut seen = Vec::new();

        evaluate(
            "01032600000001F5050000000001010100000000010326000000011006000000000101000000000000",
            |time_event| {
                seen.push(time_event);
                true
            },
        )
        .unwrap();

        assert_eq!(seen, [1525, 1552]);
    }
}
