//! Parsing block state strings as the game prints them: `minecraft:wheat[age=7,foo=bar]`.

/// A parsed block state: its block id and properties in order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ParsedState<'a> {
    pub block: &'a str,
    props: Vec<(&'a str, &'a str)>,
}

impl<'a> ParsedState<'a> {
    pub fn parse(s: &'a str) -> ParsedState<'a> {
        let Some((block, rest)) = s.split_once('[') else {
            return ParsedState { block: s, props: Vec::new() };
        };
        let body = rest.strip_suffix(']').unwrap_or(rest);
        let props = body
            .split(',')
            .filter_map(|kv| kv.split_once('='))
            .map(|(k, v)| (k.trim(), v.trim()))
            .collect();
        ParsedState { block, props }
    }

    pub fn prop(&self, key: &str) -> Option<&'a str> {
        self.props.iter().find(|(k, _)| *k == key).map(|(_, v)| *v)
    }

    pub fn prop_u32(&self, key: &str) -> Option<u32> {
        self.prop(key)?.parse().ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses() {
        let s = ParsedState::parse("minecraft:wheat[age=7,foo=bar]");
        assert_eq!(s.block, "minecraft:wheat");
        assert_eq!(s.prop_u32("age"), Some(7));
        assert_eq!(s.prop("foo"), Some("bar"));
        assert_eq!(s.prop("nope"), None);
        let plain = ParsedState::parse("minecraft:stone");
        assert_eq!(plain.block, "minecraft:stone");
        assert_eq!(plain.prop("age"), None);
    }
}
