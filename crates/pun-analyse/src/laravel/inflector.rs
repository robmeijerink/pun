//! doctrine/inflector 2.1's English rules (`Inflector\Rules\English\{Inflectible,Uninflected}`), run as its
//! `RulesetInflector` runs them: an uninflected word stays as it is, then an irregular word is substituted, then
//! the first regular transformation whose pattern matches rewrites the word.

use std::sync::LazyLock;

use pcre2::bytes::{Regex, RegexBuilder};

/// `Inflectible::getSingular()`: pattern and `preg_replace()` replacement.
const SINGULAR: &[(&str, &str)] = &[
    ("(s)tatuses$", r"\1\2tatus"),
    ("(s)tatus$", r"\1\2tatus"),
    ("(c)ampus$", r"\1\2ampus"),
    ("^(.*)(menu)s$", r"\1\2"),
    ("(quiz)zes$", r"\1"),
    ("(matr)ices$", r"\1ix"),
    ("(vert|ind)ices$", r"\1ex"),
    ("^(ox)en", r"\1"),
    ("(alias)(es)*$", r"\1"),
    ("(buffal|her|potat|tomat|volcan)oes$", r"\1o"),
    (
        "(alumn|bacill|cact|foc|fung|nucle|radi|stimul|syllab|termin|viri?)i$",
        r"\1us",
    ),
    ("([ftw]ax)es", r"\1"),
    ("(analys|ax|cris|test|thes)es$", r"\1is"),
    ("(shoe|slave)s$", r"\1"),
    ("(o)es$", r"\1"),
    ("ouses$", "ouse"),
    ("([^a])uses$", r"\1us"),
    ("([m|l])ice$", r"\1ouse"),
    ("(x|ch|ss|sh)es$", r"\1"),
    ("(m)ovies$", r"\1\2ovie"),
    ("(s)eries$", r"\1\2eries"),
    ("([^aeiouy]|qu)ies$", r"\1y"),
    ("([lr])ves$", r"\1f"),
    ("(tive)s$", r"\1"),
    ("(hive)s$", r"\1"),
    ("(drive)s$", r"\1"),
    ("(dive)s$", r"\1"),
    ("(olive)s$", r"\1"),
    ("([^fo])ves$", r"\1fe"),
    ("(^analy)ses$", r"\1sis"),
    (
        "(analy|diagno|^ba|(p)arenthe|(p)rogno|(s)ynop|(t)he)ses$",
        r"\1\2sis",
    ),
    ("(tax)a$", r"\1on"),
    ("(c)riteria$", r"\1riterion"),
    ("([ti])a(?<!regatta)$", r"\1um"),
    ("(p)eople$", r"\1\2erson"),
    ("(m)en$", r"\1an"),
    ("(c)hildren$", r"\1\2hild"),
    ("(f)eet$", r"\1oot"),
    ("(n)ews$", r"\1\2ews"),
    ("eaus$", "eau"),
    ("^tights$", "tights"),
    ("^shorts$", "shorts"),
    ("s$", ""),
];

/// `Inflectible::getPlural()`.
const PLURAL: &[(&str, &str)] = &[
    ("(s)tatus$", r"\1\2tatuses"),
    ("(quiz)$", r"\1zes"),
    ("^(ox)$", r"\1\2en"),
    ("([m|l])ouse$", r"\1ice"),
    ("(matr|vert|ind)(ix|ex)$", r"\1ices"),
    ("(x|ch|ss|sh)$", r"\1es"),
    ("([^aeiouy]|qu)y$", r"\1ies"),
    ("(hive|gulf)$", r"\1s"),
    ("(?:([^f])fe|([lr])f)$", r"\1\2ves"),
    ("sis$", "ses"),
    ("([ti])um$", r"\1a"),
    ("(tax)on$", r"\1a"),
    ("(c)riterion$", r"\1riteria"),
    ("(p)erson$", r"\1eople"),
    ("(m)an$", r"\1en"),
    ("(c)hild$", r"\1hildren"),
    ("(f)oot$", r"\1eet"),
    ("(buffal|her|potat|tomat|volcan)o$", r"\1\2oes"),
    (
        "(alumn|bacill|cact|foc|fung|nucle|radi|stimul|syllab|termin|vir)us$",
        r"\1i",
    ),
    ("us$", "uses"),
    ("(alias)$", r"\1es"),
    ("(analys|ax|cris|test|thes)is$", r"\1es"),
    ("s$", "s"),
    ("^$", ""),
    ("$", "s"),
];

/// `Inflectible::getIrregular()`: singular and plural.
const IRREGULAR: &[(&str, &str)] = &[
    ("abuse", "abuses"),
    ("alga", "algae"),
    ("atlas", "atlases"),
    ("avalanche", "avalanches"),
    ("axis", "axes"),
    ("axe", "axes"),
    ("beef", "beefs"),
    ("blouse", "blouses"),
    ("brother", "brothers"),
    ("brownie", "brownies"),
    ("cache", "caches"),
    ("cafe", "cafes"),
    ("canvas", "canvases"),
    ("cave", "caves"),
    ("chateau", "chateaux"),
    ("child", "children"),
    ("cookie", "cookies"),
    ("corpus", "corpuses"),
    ("cow", "cows"),
    ("criterion", "criteria"),
    ("curriculum", "curricula"),
    ("curve", "curves"),
    ("demo", "demos"),
    ("die", "dice"),
    ("domino", "dominoes"),
    ("echo", "echoes"),
    ("emphasis", "emphases"),
    ("epoch", "epochs"),
    ("foe", "foes"),
    ("foot", "feet"),
    ("fungus", "fungi"),
    ("ganglion", "ganglions"),
    ("gas", "gases"),
    ("genie", "genies"),
    ("genus", "genera"),
    ("goose", "geese"),
    ("graffito", "graffiti"),
    ("grave", "graves"),
    ("hippopotamus", "hippopotami"),
    ("hoax", "hoaxes"),
    ("hoof", "hoofs"),
    ("human", "humans"),
    ("iris", "irises"),
    ("larva", "larvae"),
    ("leaf", "leaves"),
    ("lens", "lenses"),
    ("loaf", "loaves"),
    ("man", "men"),
    ("medium", "media"),
    ("memorandum", "memoranda"),
    ("money", "monies"),
    ("mongoose", "mongooses"),
    ("motto", "mottoes"),
    ("move", "moves"),
    ("mythos", "mythoi"),
    ("neurosis", "neuroses"),
    ("niche", "niches"),
    ("niveau", "niveaux"),
    ("nucleus", "nuclei"),
    ("numen", "numina"),
    ("nursery", "nurseries"),
    ("oasis", "oases"),
    ("occiput", "occiputs"),
    ("octopus", "octopuses"),
    ("opus", "opuses"),
    ("ox", "oxen"),
    ("passerby", "passersby"),
    ("penis", "penises"),
    ("person", "people"),
    ("plateau", "plateaux"),
    ("runner-up", "runners-up"),
    ("safe", "safes"),
    ("save", "saves"),
    ("sex", "sexes"),
    ("sieve", "sieves"),
    ("soliloquy", "soliloquies"),
    ("son-in-law", "sons-in-law"),
    ("stadium", "stadiums"),
    ("syllabus", "syllabi"),
    ("testis", "testes"),
    ("thief", "thieves"),
    ("tooth", "teeth"),
    ("tornado", "tornadoes"),
    ("trilby", "trilbys"),
    ("turf", "turfs"),
    ("valve", "valves"),
    ("volcano", "volcanoes"),
    ("wave", "waves"),
    ("zombie", "zombies"),
];

/// `Uninflected::getDefault()`.
const UNINFLECTED: &[&str] = &[
    r"\w+media",
    "advice",
    "aircraft",
    "amoyese",
    "art",
    "audio",
    "baggage",
    "bison",
    "borghese",
    "bream",
    "breeches",
    "britches",
    "buffalo",
    "butter",
    "cantus",
    "carp",
    "cattle",
    "chassis",
    "clippers",
    "clothing",
    "coal",
    "cod",
    "coitus",
    "compensation",
    "congoese",
    "contretemps",
    "coreopsis",
    "corps",
    "cotton",
    "data",
    "debris",
    "deer",
    "diabetes",
    "djinn",
    "education",
    "eland",
    "elk",
    "emoji",
    "equipment",
    "evidence",
    "faroese",
    "feedback",
    "fish",
    "flounder",
    "flour",
    "foochowese",
    "food",
    "furniture",
    "gallows",
    "genevese",
    "genoese",
    "gilbertese",
    "gold",
    "headquarters",
    "herpes",
    "hijinks",
    "homework",
    "hottentotese",
    "impatience",
    "information",
    "innings",
    "jackanapes",
    "jeans",
    "jedi",
    "kin",
    "kiplingese",
    "knowledge",
    "kongoese",
    "leather",
    "love",
    "lucchese",
    "luggage",
    "mackerel",
    "Maltese",
    "management",
    "metadata",
    "mews",
    "money",
    "moose",
    "mumps",
    "music",
    "nankingese",
    "news",
    "nexus",
    "niasese",
    "nutrition",
    "offspring",
    "oil",
    "patience",
    "pekingese",
    "piedmontese",
    "pincers",
    "pistoiese",
    "plankton",
    "pliers",
    "pokemon",
    "police",
    "polish",
    "portuguese",
    "proceedings",
    "progress",
    "rabies",
    "rain",
    "research",
    "rhinoceros",
    "rice",
    "salmon",
    "sand",
    "sarawakese",
    "scissors",
    "sea[- ]bass",
    "series",
    "shavese",
    "shears",
    "sheep",
    "siemens",
    "silk",
    "sms",
    "soap",
    "social media",
    "spam",
    "species",
    "staff",
    "sugar",
    "swine",
    "talent",
    "toothpaste",
    "traffic",
    "travel",
    "trousers",
    "trout",
    "tuna",
    "us",
    "vermontese",
    "vinegar",
    "weather",
    "wenchowese",
    "wheat",
    "whiting",
    "wildebeest",
    "wood",
    "wool",
    "yengeese",
];

/// `Uninflected::getSingular()` after the defaults.
const UNINFLECTED_SINGULAR: &[&str] = &[
    ".*ss", "clothes", "data", "fascia", "fuchsia", "galleria", "mafia", "militia", "pants",
    "petunia", "sepia", "trivia", "utopia",
];

/// `Uninflected::getPlural()` after the defaults.
const UNINFLECTED_PLURAL: &[&str] = &["people", "trivia", r"\w+ware$", "media"];

/// `new Pattern($pattern)`'s regex, `/$pattern/i`, without the `u` modifier.
fn regex(pattern: &str) -> Regex {
    RegexBuilder::new()
        .caseless(true)
        .build(pattern)
        .expect("a valid pattern")
}

struct Ruleset {
    regular: Vec<(Regex, &'static str)>,
    uninflected: Regex,
    /// From and to, in the order `Substitutions` keys them: a later entry with the same key wins.
    irregular: Vec<(&'static str, &'static str)>,
}

impl Ruleset {
    fn new(
        regular: &[(&str, &'static str)],
        uninflected: &[&str],
        irregular: Vec<(&'static str, &'static str)>,
    ) -> Self {
        // `Patterns`: `/^(?:p1|p2|...)$/i`.
        let all: Vec<&str> = UNINFLECTED.iter().chain(uninflected).copied().collect();
        Ruleset {
            regular: regular.iter().map(|&(p, r)| (regex(p), r)).collect(),
            uninflected: regex(&format!("^(?:{})$", all.join("|"))),
            irregular,
        }
    }

    /// `RulesetInflector::inflect()` with this one ruleset.
    fn inflect(&self, word: &str) -> String {
        if word.is_empty() {
            return String::new();
        }
        if self.uninflected.is_match(word.as_bytes()).unwrap_or(false) {
            return word.to_string();
        }
        let irregular = self.substitute(word);
        if irregular != word {
            return irregular;
        }
        for (pattern, replacement) in &self.regular {
            if pattern.is_match(word.as_bytes()).unwrap_or(false) {
                return preg_replace(pattern, replacement, word);
            }
        }
        word.to_string()
    }

    /// `Substitutions::inflect()`.
    fn substitute(&self, word: &str) -> String {
        let lower = word.to_ascii_lowercase();
        let Some(&(_, to)) = self.irregular.iter().rev().find(|(from, _)| *from == lower) else {
            return word.to_string();
        };
        if lower.as_bytes()[0] == word.as_bytes()[0] {
            return to.to_string();
        }
        to[..1].to_ascii_uppercase() + &to[1..]
    }
}

/// `preg_replace($regex, $replacement, $word)`, whose replacements use only `\N` references.
fn preg_replace(pattern: &Regex, replacement: &str, word: &str) -> String {
    let subject = word.as_bytes();
    let mut out = Vec::new();
    let mut last = 0;
    for caps in pattern.captures_iter(subject) {
        let caps = caps.expect("the match succeeds");
        let whole = caps.get(0).expect("group 0 is the match");
        out.extend_from_slice(&subject[last..whole.start()]);
        let mut rest = replacement.as_bytes();
        while let Some((&b, tail)) = rest.split_first() {
            if b == b'\\'
                && let Some(&d) = tail.first().filter(|d| d.is_ascii_digit())
            {
                if let Some(group) = caps.get(usize::from(d - b'0')) {
                    out.extend_from_slice(group.as_bytes());
                }
                rest = &tail[1..];
            } else {
                out.push(b);
                rest = tail;
            }
        }
        last = whole.end();
    }
    out.extend_from_slice(&subject[last..]);
    String::from_utf8_lossy(&out).into_owned()
}

static PLURALIZER: LazyLock<Ruleset> =
    LazyLock::new(|| Ruleset::new(PLURAL, UNINFLECTED_PLURAL, IRREGULAR.to_vec()));

static SINGULARIZER: LazyLock<Ruleset> = LazyLock::new(|| {
    // `getFlippedSubstitutions()`.
    let flipped = IRREGULAR.iter().map(|&(from, to)| (to, from)).collect();
    Ruleset::new(SINGULAR, UNINFLECTED_SINGULAR, flipped)
});

/// `Inflector::pluralize()`.
pub(super) fn pluralize(word: &str) -> String {
    PLURALIZER.inflect(word)
}

/// `Inflector::singularize()`.
pub(super) fn singularize(word: &str) -> String {
    SINGULARIZER.inflect(word)
}
