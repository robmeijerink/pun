use std::sync::LazyLock;

use pun_tokens::php_compat::{mb_strtolower, mb_strtoupper, preg_compile};

use super::inflector;

pub(super) fn class_basename(class: &str) -> &str {
    class.rsplit('\\').next().unwrap_or(class)
}

pub(crate) fn snake(value: &str) -> String {
    let mut out = String::new();
    for c in value.chars() {
        if c.is_ascii_uppercase() && !out.is_empty() {
            out.push('_');
        }
        out.push(c.to_ascii_lowercase());
    }
    out
}

pub(super) fn studly(value: &str) -> String {
    value
        .split(['-', '_', ' '])
        .map(|w| {
            let mut c = w.chars();
            c.next().map_or_else(String::new, |f| {
                f.to_ascii_uppercase().to_string() + c.as_str()
            })
        })
        .collect()
}

pub(crate) fn camel(value: &str) -> String {
    let s = studly(value);
    let mut c = s.chars();
    c.next().map_or_else(String::new, |f| {
        f.to_ascii_lowercase().to_string() + c.as_str()
    })
}

pub(super) fn plural_studly(value: &str) -> String {
    let split = value
        .char_indices()
        .filter(|&(i, c)| i > 0 && c.is_ascii_uppercase())
        .map(|(i, _)| i)
        .next_back()
        .unwrap_or(0);
    format!("{}{}", &value[..split], plural(&value[split..]))
}

/// Pluralizer::plural() with a count of 2.
fn plural(value: &str) -> String {
    static WORD_END: LazyLock<pcre2::bytes::Regex> = LazyLock::new(|| {
        preg_compile(r"/^(.*)[A-Za-z0-9\x{0080}-\x{FFFF}]$/u").expect("a valid pattern")
    });
    if ["recommended", "related"].contains(&value.to_ascii_lowercase().as_str())
        || !WORD_END.is_match(value.as_bytes()).unwrap_or(false)
    {
        return value.to_string();
    }
    match_case(&inflector::pluralize(value), value)
}

/// Pluralizer::singular().
pub(super) fn singular(value: &str) -> String {
    match_case(&inflector::singularize(value), value)
}

/// Pluralizer::matchCase(): the first of mb_strtolower, mb_strtoupper and ucfirst that leaves `comparison` as it
/// is, applied to `value`. Its last function, ucwords, never applies: a word ucfirst changes, ucwords changes too.
fn match_case(value: &str, comparison: &str) -> String {
    let functions: [fn(&str) -> String; 3] = [
        |s| String::from_utf8_lossy(&mb_strtolower(s.as_bytes())).into_owned(),
        |s| String::from_utf8_lossy(&mb_strtoupper(s.as_bytes())).into_owned(),
        ucfirst,
    ];
    for function in functions {
        if function(comparison) == comparison {
            return function(value);
        }
    }
    value.to_string()
}

fn ucfirst(s: &str) -> String {
    let mut c = s.chars();
    c.next().map_or_else(String::new, |f| {
        f.to_ascii_uppercase().to_string() + c.as_str()
    })
}

#[cfg(test)]
mod tests {
    /// Word, `Str::plural()`, `Str::pluralStudly()` and `Str::singular()` from Laravel 13.44.1 with
    /// doctrine/inflector 2.1.1.
    const CASES: &[(&str, &str, &str, &str)] = &[
        ("Post", "Posts", "Posts", "Post"),
        ("Category", "Categories", "Categories", "Category"),
        ("Box", "Boxes", "Boxes", "Box"),
        ("post", "posts", "posts", "post"),
        ("category", "categories", "categories", "category"),
        ("box", "boxes", "boxes", "box"),
        ("Analysis", "Analyses", "Analyses", "Analysi"),
        ("analysis", "analyses", "analyses", "analysi"),
        ("Status", "Statuses", "Statuses", "Status"),
        ("status", "statuses", "statuses", "status"),
        ("Progress", "Progress", "Progress", "Progress"),
        ("progress", "progress", "progress", "progress"),
        ("Person", "People", "People", "Person"),
        ("person", "people", "people", "person"),
        ("Child", "Children", "Children", "Child"),
        ("child", "children", "children", "child"),
        ("POST", "POSTS", "POSTS", "POST"),
        ("PERSON", "PEOPLE", "PERSONS", "PERSON"),
        ("ANALYSIS", "ANALYSES", "ANALYSIS", "ANALYSI"),
        ("PROGRESS", "PROGRESS", "PROGRESS", "PROGRESS"),
        ("CHILD", "CHILDREN", "CHILDS", "CHILD"),
        ("STATUS", "STATUSES", "STATUS", "STATUS"),
        ("pErson", "people", "pErsons", "pErson"),
        ("PeRsOn", "People", "PeRsOns", "PeRsOn"),
        ("PostTag", "PostTags", "PostTags", "PostTag"),
        ("BlogPost", "BlogPosts", "BlogPosts", "BlogPost"),
        ("UserStatus", "UserStatuses", "UserStatuses", "UserStatus"),
        ("TeamPerson", "TeamPeople", "TeamPeople", "TeamPerson"),
        (
            "ChildProgress",
            "ChildProgresses",
            "ChildProgress",
            "ChildProgress",
        ),
        (
            "UserAnalysis",
            "UserAnalyses",
            "UserAnalyses",
            "UserAnalysi",
        ),
        ("Quiz", "Quizzes", "Quizzes", "Quiz"),
        ("Ox", "Oxen", "Oxen", "Ox"),
        ("Mouse", "Mice", "Mice", "Mouse"),
        ("Matrix", "Matrices", "Matrices", "Matrix"),
        ("Vertex", "Vertices", "Vertices", "Vertex"),
        ("Index", "Indices", "Indices", "Index"),
        ("Church", "Churches", "Churches", "Church"),
        ("Kiss", "Kisses", "Kisses", "Kiss"),
        ("Dish", "Dishes", "Dishes", "Dish"),
        ("Fly", "Flies", "Flies", "Fly"),
        ("Day", "Days", "Days", "Day"),
        ("Soliloquy", "Soliloquies", "Soliloquies", "Soliloquy"),
        ("Hive", "Hives", "Hives", "Hive"),
        ("Gulf", "Gulfs", "Gulfs", "Gulf"),
        ("Knife", "Knives", "Knives", "Knife"),
        ("Wolf", "Wolves", "Wolves", "Wolf"),
        ("Leaf", "Leaves", "Leaves", "Leaf"),
        ("Crisis", "Crises", "Crises", "Crisi"),
        ("Medium", "Media", "Media", "Medium"),
        ("Datum", "Data", "Data", "Datum"),
        ("Taxon", "Taxa", "Taxa", "Taxon"),
        ("Criterion", "Criteria", "Criteria", "Criterion"),
        ("Woman", "Women", "Women", "Woman"),
        ("Foot", "Feet", "Feet", "Foot"),
        ("Potato", "Potatoes", "Potatoes", "Potato"),
        ("Cactus", "Cacti", "Cacti", "Cactu"),
        ("Bus", "Buses", "Buses", "Bu"),
        ("Alias", "Aliases", "Aliases", "Alias"),
        ("Thesis", "Theses", "Theses", "Thesi"),
        ("News", "News", "News", "News"),
        ("Series", "Series", "Series", "Series"),
        ("Sheep", "Sheep", "Sheep", "Sheep"),
        ("Hardware", "Hardware", "Hardware", "Hardware"),
        ("Software", "Software", "Software", "Software"),
        ("Media", "Media", "Media", "Medium"),
        ("Multimedia", "Multimedia", "Multimedia", "Multimedia"),
        ("People", "People", "People", "Person"),
        ("Trivia", "Trivia", "Trivia", "Trivia"),
        ("Recommended", "Recommended", "Recommended", "Recommended"),
        ("Related", "Related", "Related", "Related"),
        ("RELATED", "RELATED", "RELATEDS", "RELATED"),
        ("Axis", "Axes", "Axes", "Axi"),
        ("Axe", "Axes", "Axes", "Axe"),
        ("Goose", "Geese", "Geese", "Goose"),
        ("Tooth", "Teeth", "Teeth", "Tooth"),
        ("Money", "Money", "Money", "Money"),
        ("Passerby", "Passersby", "Passersby", "Passerby"),
        ("Zombie", "Zombies", "Zombies", "Zombie"),
        ("Movie", "Movies", "Movies", "Movie"),
        ("User", "Users", "Users", "User"),
        ("Address", "Addresses", "Addresses", "Address"),
        ("Photo", "Photos", "Photos", "Photo"),
        ("Hero", "Heroes", "Heroes", "Hero"),
        ("Glass", "Glasses", "Glasses", "Glass"),
        ("Class", "Classes", "Classes", "Class"),
        ("Bonus", "Bonuses", "Bonuses", "Bonu"),
        ("Campus", "Campuses", "Campuses", "Campus"),
        ("Virus", "Viri", "Viri", "Viru"),
        ("Octopus", "Octopuses", "Octopuses", "Octopu"),
        ("Fungus", "Fungi", "Fungi", "Fungu"),
        ("Genus", "Genera", "Genera", "Genu"),
        ("Us", "Us", "Us", "Us"),
        ("Equipment", "Equipment", "Equipment", "Equipment"),
        ("Information", "Information", "Information", "Information"),
        ("Data", "Data", "Data", "Data"),
        ("Metadata", "Metadata", "Metadata", "Metadata"),
        ("Feedback", "Feedback", "Feedback", "Feedback"),
        ("Fish", "Fish", "Fish", "Fish"),
        ("Deer", "Deer", "Deer", "Deer"),
        ("Pokemon", "Pokemon", "Pokemon", "Pokemon"),
        ("Moose", "Moose", "Moose", "Moose"),
        ("Corpus", "Corpuses", "Corpuses", "Corpu"),
        ("Posts", "Posts", "Posts", "Post"),
        ("Categories", "Categories", "Categories", "Category"),
        ("Boxes", "Boxes", "Boxes", "Box"),
        ("Analyses", "Analyses", "Analyses", "Analysis"),
        ("Statuses", "Statuses", "Statuses", "Status"),
        ("Children", "Childrens", "Childrens", "Child"),
        ("Quizzes", "Quizzes", "Quizzes", "Quiz"),
        ("Oxen", "Oxens", "Oxens", "Ox"),
        ("Mice", "Mices", "Mices", "Mouse"),
        ("Matrices", "Matrices", "Matrices", "Matrix"),
        ("Indices", "Indices", "Indices", "Index"),
        ("Aliases", "Aliases", "Aliases", "Alias"),
        ("Buffaloes", "Buffaloes", "Buffaloes", "Buffalo"),
        ("Cacti", "Cactis", "Cactis", "Cactus"),
        ("Taxes", "Taxes", "Taxes", "Tax"),
        ("Axes", "Axes", "Axes", "Axe"),
        ("Crises", "Crises", "Crises", "Crisis"),
        ("Shoes", "Shoes", "Shoes", "Shoe"),
        ("Heroes", "Heroes", "Heroes", "Hero"),
        ("Houses", "Houses", "Houses", "House"),
        ("Buses", "Buses", "Buses", "Bus"),
        ("Churches", "Churches", "Churches", "Church"),
        ("Movies", "Movies", "Movies", "Movie"),
        ("Flies", "Flies", "Flies", "Fly"),
        ("Wolves", "Wolves", "Wolves", "Wolf"),
        ("Knives", "Knives", "Knives", "Knife"),
        ("Hives", "Hives", "Hives", "Hive"),
        ("Drives", "Drives", "Drives", "Drive"),
        ("Olives", "Olives", "Olives", "Olive"),
        ("Archives", "Archives", "Archives", "Archive"),
        ("Diagnoses", "Diagnoses", "Diagnoses", "Diagnosis"),
        ("Parentheses", "Parentheses", "Parentheses", "Parenthesis"),
        ("Taxa", "Taxas", "Taxas", "Taxon"),
        ("Criteria", "Criterias", "Criterias", "Criterion"),
        ("Men", "Mens", "Mens", "Man"),
        ("Feet", "Feets", "Feets", "Foot"),
        ("Plateaus", "Plateauses", "Plateauses", "Plateau"),
        ("Tights", "Tights", "Tights", "Tights"),
        ("Shorts", "Shorts", "Shorts", "Shorts"),
        ("Users", "Users", "Users", "User"),
        ("RoleUser", "RoleUsers", "RoleUsers", "RoleUser"),
        ("Glasses", "Glasses", "Glasses", "Glass"),
        ("Clothes", "Clothes", "Clothes", "Clothes"),
        ("Pants", "Pants", "Pants", "Pants"),
        ("STATUSES", "STATUSES", "STATUSES", "STATUS"),
        ("PEOPLE", "PEOPLE", "PEOPLES", "PERSON"),
        ("Campuses", "Campuses", "Campuses", "Campus"),
        ("Menus", "Menuses", "Menuses", "Menu"),
        ("Viri", "Viris", "Viris", "Virus"),
        ("Bases", "Bases", "Bases", "Basis"),
        ("Theses", "Theses", "Theses", "Thesis"),
        ("Syllabi", "Syllabis", "Syllabis", "Syllabus"),
        ("Leaves", "Leaves", "Leaves", "Leaf"),
        ("Geese", "Geeses", "Geeses", "Goose"),
        ("Teeth", "Teeths", "Teeths", "Tooth"),
        ("Monies", "Monies", "Monies", "Money"),
        ("Dice", "Dices", "Dices", "Die"),
        ("Regatta", "Regattas", "Regattas", "Regatta"),
        ("Atria", "Atrias", "Atrias", "Atrium"),
        ("Curricula", "Curriculas", "Curriculas", "Curriculum"),
        ("Zombies", "Zombies", "Zombies", "Zombie"),
        ("Cookies", "Cookies", "Cookies", "Cookie"),
        ("Emphases", "Emphases", "Emphases", "Emphasis"),
        ("Oases", "Oases", "Oases", "Oasis"),
        ("Lenses", "Lenses", "Lenses", "Lens"),
        ("post-it", "post-its", "post-its", "post-it"),
        ("Café", "Cafés", "Cafés", "Café"),
        ("Ñandú", "Ñandús", "Ñandús", "Ñandú"),
        ("x", "xes", "xes", "x"),
        ("A", "AS", "AS", "A"),
        ("", "", "", ""),
    ];

    #[test]
    fn plural_and_singular_match_laravel() {
        for &(word, plural, plural_studly, singular) in CASES {
            assert_eq!(super::plural(word), plural, "Str::plural({word:?})");
            assert_eq!(
                super::plural_studly(word),
                plural_studly,
                "Str::pluralStudly({word:?})"
            );
            assert_eq!(super::singular(word), singular, "Str::singular({word:?})");
        }
    }
}
