use crate::describeconj::DescribeConj;
use crate::describedates::DescribeDates;
use crate::describedesc::DescribeDesc;
use crate::describegroup::DescribeGroup;
use crate::describerepeat::DescribeRepeat;
use crate::describeruns::DescribeRuns;
use crate::describetime::DescribeTime;
use crate::token::{Token, TokenData, TokenType};

/// What one block says.
pub struct DescribeBlock;

impl DescribeBlock {
    /// `arg` is the token after the block: its argument list, or the arguments of an R block
    pub fn of(ty: TokenType, arg: Option<&Token>) -> DescribeDesc {
        let part = |kind: &'static str, group: DescribeGroup| DescribeDesc::of(DescribeConj::of(kind, group));
        let args: &[Token] = match arg.map(|t| &t.data) {
            Some(TokenData::Args(list)) => list,
            _ => &[],
        };
        let values = |min, max, inclusive| DescribeGroup::of_values(DescribeRuns::expand(args, min, max, inclusive));
        match ty {
            TokenType::BlockAll => DescribeDesc::always(),
            TokenType::BlockNone => DescribeDesc::never(),
            TokenType::BlockDw => part("weekday", values(Some(1), Some(7), true)),
            TokenType::BlockDm => part("monthday", values(Some(1), Some(31), true)),
            TokenType::BlockRdm => part("reverseday", values(Some(1), Some(31), true)),
            TokenType::BlockM => part("month", values(Some(1), Some(12), true)),
            TokenType::BlockY => part("year", values(None, None, true)),
            TokenType::BlockH => part("time", DescribeGroup::of_spans(&DescribeTime::hours(&DescribeRuns::expand(args, Some(0), Some(23), false)))),
            TokenType::BlockN => part("minute", values(Some(0), Some(59), false)),
            TokenType::BlockS => part("second", values(Some(0), Some(59), false)),
            TokenType::BlockT => part("time", DescribeGroup::of_spans(&args.iter().map(DescribeTime::item).collect::<Vec<_>>())),
            TokenType::BlockD => part("date", DescribeGroup::of_dates(&DescribeDates::entries(args), true)),
            _ => {
                let text = match arg.map(|t| &t.data) {
                    Some(TokenData::R(r)) => DescribeRepeat::text(r),
                    _ => String::new(),
                };
                part("repeat", DescribeGroup::of_items(vec![text]))
            }
        }
    }
}
