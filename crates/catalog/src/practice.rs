//! Practice data for Plan my analysis (P8.6e): for every kind of question the
//! plan can answer, a data frame to try it on, taken from data that comes
//! with R (its `datasets` package and the packages installed with every R:
//! MASS, survival, nlme), and one survey from the `survey` package that the
//! survey dialogs need anyway. RCraft ships no data of its own: the dialog
//! copies the data frame into the workspace, and R's help page for it gives
//! its source.
//!
//! The words shown are plain (what the data is about, how many); R's names
//! appear only in the R the dialog shows. Each example carries the answers
//! the plan is made from once its data frame is in, so "Try it" ends
//! in a plan on that data.

use rcraft_rcodegen::dialog::{Opt, Spec, Widget};

use crate::data::BASE;
use crate::plan::{Aim, Answers, Design, Groups, Outcome, Step, Val};

/// One practice data frame.
#[derive(Debug)]
pub struct Practice {
    /// The data frame it makes (also the dialog's choice).
    pub frame: &'static str,
    /// The kind of question, in the plan's own words.
    pub kind: &'static str,
    /// What the data is about, in plain words.
    pub title: &'static str,
    /// A question to try on it, in plain words.
    pub question: &'static str,
    /// What the rows are, short: "60 guinea pigs".
    pub what: &'static str,
    /// How many rows it has.
    pub rows: usize,
    /// The R that makes `frame`.
    pub code: &'static str,
    /// The answers the plan is made from on this data.
    pub answers: fn() -> Answers,
}

impl Practice {
    /// Plain words for a list: the title and the row count.
    pub fn label(&self) -> String {
        format!("{} ({} rows)", self.title, thousands(self.rows))
    }

    /// Where the data comes from, in a sentence or two, as R's help page
    /// for it gives the source.
    pub fn source(&self) -> &'static str {
        SOURCES
            .iter()
            .find(|(f, _)| *f == self.frame)
            .map_or("", |(_, s)| *s)
    }

    /// Needs the survey package (the one example not installed with R).
    pub fn needs_survey(&self) -> bool {
        self.code.contains("package = \"survey\"")
    }

    /// The dialog that makes it, with this example chosen.
    pub fn step(&'static self) -> Step {
        let spec = if self.needs_survey() {
            &PRACTICE_SURVEY
        } else {
            &PRACTICE_DATA
        };
        Step {
            spec,
            why: String::new(),
            set: vec![("result", Val::Text(self.frame.to_string()))],
            stata: None,
        }
    }

    /// The answers, with the row count filled in.
    pub fn plan_answers(&self) -> Answers {
        let mut a = (self.answers)();
        a.size = u64::try_from(self.rows).ok();
        a.words = WORDS
            .iter()
            .filter(|(f, ..)| *f == self.frame)
            .map(|(_, c, w)| ((*c).to_string(), (*w).to_string()))
            .collect();
        let used = a.used();
        a.words.retain(|(c, _)| used.contains(c));
        a
    }
}

/// Where each practice data frame comes from, in plain words, from the
/// source and description on R's help page for it.
const SOURCES: &[(&str, &str)] = &[
    (
        "airquality",
        "Daily readings in New York, May to September 1973, from the New York State Department \
         of Conservation and the National Weather Service. It comes with R.",
    ),
    (
        "students",
        "Answers from statistics students at the University of Adelaide. It comes with R.",
    ),
    (
        "ToothGrowth",
        "A vitamin C study on guinea pigs (Crampton, 1947), in which each animal got one of \
         three doses. It comes with R.",
    ),
    (
        "PlantGrowth",
        "A plant-growing experiment with a control group and two treatments (Dobson, 1983). It \
         comes with R.",
    ),
    (
        "sleep_wide",
        "A 1905 trial of two sleeping drugs on the same 10 patients (Cushny and Peebles), used \
         in Student's 1908 paper that introduced the t-test. It comes with R.",
    ),
    (
        "birthwt",
        "Births at Baystate Medical Center in Springfield, Massachusetts, in 1986 (Hosmer and \
         Lemeshow). It comes with R.",
    ),
    (
        "InsectSprays",
        "A field experiment with six insect sprays (Beall, 1942). It comes with R.",
    ),
    (
        "lung",
        "Patients with advanced lung cancer, from the North Central Cancer Treatment Group. It \
         comes with R.",
    ),
    (
        "mtcars",
        "Motor Trend magazine's 1974 road tests of 1973 and 1974 models. It comes with R.",
    ),
    (
        "iris",
        "Measurements of 50 flowers from each of three kinds of iris (Fisher, 1936). It comes \
         with R.",
    ),
    (
        "quine",
        "Days absent from school for children in Walgett, New South Wales, Australia (Quine, in \
         Aitkin, 1978). It comes with R.",
    ),
    (
        "jaw",
        "A growth study of children's jaws, measured at ages 8, 10, 12 and 14 (Potthoff and \
         Roy, 1964). It comes with R.",
    ),
    (
        "bacteria",
        "Tests for an ear-infection bacterium in children in Australia's Northern Territory. It \
         comes with R.",
    ),
    (
        "seizures",
        "A trial in people with epilepsy, each randomly assigned to a drug or a placebo (Thall \
         and Vail, 1990). It comes with R.",
    ),
    (
        "maths",
        "Math scores from the 1982 High School and Beyond survey of US schools. It comes with R.",
    ),
    (
        "passengers",
        "Monthly international airline passengers, 1949 to 1960 (Box and Jenkins). It comes \
         with R.",
    ),
    (
        "apistrat",
        "A sample of California schools, drawn separately from elementary, middle and high \
         schools, with their Academic Performance Index. It comes with R's survey package.",
    ),
];

/// Plain words for the columns the plans use, by data frame, so the
/// question and the report say "tooth length", not `len`.
const WORDS: &[(&str, &str, &str)] = &[
    ("airquality", "Ozone", "ozone level"),
    ("airquality", "Month", "month"),
    ("students", "Exer", "how often they exercise"),
    ("students", "Smoke", "how much they smoke"),
    ("students", "Sex", "sex"),
    ("ToothGrowth", "len", "tooth length"),
    ("ToothGrowth", "supp", "supplement type"),
    ("PlantGrowth", "weight", "plant weight"),
    ("PlantGrowth", "group", "treatment"),
    ("sleep_wide", "drug1", "extra sleep on the first drug"),
    ("sleep_wide", "drug2", "extra sleep on the second drug"),
    ("sleep_wide", "ID", "person"),
    ("birthwt", "low", "a low birth weight"),
    ("birthwt", "bwt", "birth weight"),
    ("birthwt", "smoker", "smoking"),
    ("birthwt", "smoke", "smoking"),
    ("birthwt", "age", "the mother's age"),
    ("birthwt", "lwt", "the mother's weight"),
    ("birthwt", "race", "race"),
    ("InsectSprays", "count", "the number of insects"),
    ("InsectSprays", "spray", "spray"),
    ("lung", "time", "survival time"),
    ("lung", "died", "death"),
    ("lung", "sex", "sex"),
    ("lung", "age", "age"),
    ("mtcars", "mpg", "fuel economy (miles per gallon)"),
    ("mtcars", "wt", "weight"),
    ("mtcars", "hp", "horsepower"),
    ("iris", "Species", "species"),
    ("iris", "Petal.Length", "petal length"),
    ("iris", "Sepal.Length", "sepal length"),
    ("quine", "Days", "days absent"),
    ("quine", "Eth", "ethnic background"),
    ("quine", "Sex", "sex"),
    ("quine", "Age", "age group"),
    ("jaw", "distance", "jaw size"),
    ("jaw", "age", "age"),
    ("jaw", "sex", "sex"),
    ("jaw", "child", "child"),
    ("bacteria", "infected", "infection"),
    ("bacteria", "trt", "treatment"),
    ("bacteria", "ID", "child"),
    ("seizures", "count", "the number of seizures"),
    ("seizures", "trt", "treatment"),
    ("seizures", "age", "age"),
    ("seizures", "subject", "person"),
    ("maths", "MathAch", "math score"),
    ("maths", "SES", "family background"),
    ("maths", "School", "school"),
    ("passengers", "passengers", "the number of passengers"),
    ("passengers", "month", "month"),
    ("apistrat", "api00", "test score"),
    ("apistrat", "meals", "the share of pupils on free meals"),
    ("apistrat", "ell", "the share of pupils learning English"),
    ("apistrat", "pw", "sampling weight"),
];

/// 7185 as "7,185".
pub(crate) fn thousands(n: usize) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    out
}

#[allow(clippy::too_many_arguments)]
fn answers(
    aim: Aim,
    outcome: Outcome,
    design: Design,
    groups: Groups,
    y: &str,
    group: &str,
    others: &[&str],
    extra: &[(&str, &str)],
) -> Answers {
    let mut a = Answers {
        aim,
        outcome,
        design,
        groups,
        y: y.into(),
        group: group.into(),
        others: others.iter().map(|s| (*s).to_string()).collect(),
        ..Answers::default()
    };
    for (k, v) in extra {
        let v = (*v).to_string();
        match *k {
            "event" => a.event = v,
            "second" => a.second = v,
            "cluster" => a.cluster = v,
            "time" => a.time = v,
            "weights" => a.weights = v,
            _ => {}
        }
    }
    a
}

const TOOTH: &str = "ToothGrowth <- as.data.frame(datasets::ToothGrowth)";
const PLANTS: &str = "PlantGrowth <- as.data.frame(datasets::PlantGrowth)";
const INSECTS: &str = "InsectSprays <- as.data.frame(datasets::InsectSprays)";
const CARS: &str = "mtcars <- as.data.frame(datasets::mtcars)";
const IRIS: &str = "iris <- as.data.frame(datasets::iris)";
const AIR_QUALITY: &str = "airquality <- as.data.frame(datasets::airquality)\n\
                           airquality$Month <- factor(month.name[airquality$Month], levels = month.name[5:9])";
const SLEEP: &str = "sleep_wide <- with(datasets::sleep, data.frame(ID = ID[group == 1], \
                     drug1 = extra[group == 1], drug2 = extra[group == 2]))";
const BIRTHS: &str = "birthwt <- MASS::birthwt\n\
                      birthwt$smoker <- factor(birthwt$smoke, levels = 0:1, labels = c(\"no\", \"yes\"))\n\
                      birthwt$race <- factor(birthwt$race, levels = 1:3, labels = c(\"white\", \"black\", \"other\"))";
const STUDENTS: &str = "students <- MASS::survey[c(\"Sex\", \"Age\", \"Exer\", \"Smoke\")]\n\
                        students$Exer <- factor(students$Exer, levels = c(\"None\", \"Some\", \"Freq\"))\n\
                        students$Smoke <- factor(students$Smoke, levels = c(\"Never\", \"Occas\", \"Regul\", \"Heavy\"), ordered = TRUE)";
const SCHOOL: &str = "quine <- MASS::quine";
const LUNG: &str = "lung <- survival::lung\n\
                    lung$died <- as.integer(lung$status == 2)\n\
                    lung$sex <- factor(lung$sex, levels = 1:2, labels = c(\"male\", \"female\"))";
const JAW: &str = "jaw <- data.frame(child = factor(as.character(nlme::Orthodont$Subject)), \
                   age = nlme::Orthodont$age, distance = nlme::Orthodont$distance, \
                   sex = factor(as.character(nlme::Orthodont$Sex)))";
const BACTERIA: &str = "bacteria <- MASS::bacteria\n\
                        bacteria$infected <- as.integer(bacteria$y == \"y\")";
const SEIZURES: &str =
    "seizures <- MASS::epil[c(\"subject\", \"period\", \"trt\", \"age\", \"y\")]\n\
                        names(seizures)[names(seizures) == \"y\"] <- \"count\"";
const MATHS: &str = "maths <- data.frame(School = factor(as.character(nlme::MathAchieve$School)), \
                     SES = nlme::MathAchieve$SES, Sex = factor(as.character(nlme::MathAchieve$Sex)), \
                     MathAch = nlme::MathAchieve$MathAch)";
const PASSENGERS: &str =
    "passengers <- data.frame(month = seq(as.Date(\"1949-01-01\"), by = \"month\", \
                          length.out = 144), passengers = as.numeric(datasets::AirPassengers))";
const SCHOOLS: &str =
    "apistrat <- local({\n  data(api, package = \"survey\", envir = environment())\n  \
                       apistrat\n})";

use Aim::{Cause, Compare, Describe, Relate, Time};
use Design::{Grouped, Once, Repeated, Series, Survey};
use Groups::{More, Two};
use Outcome::{Categories, Count, Event, Number, Ordered, YesNo};

/// Every practice example, in the order Find data lists them.
pub const PRACTICE: &[Practice] = &[
    Practice {
        frame: "airquality",
        kind: "Describe: a number",
        title: "Daily air quality in New York, with gaps",
        question: "How much ozone is in New York's air, month by month?",
        what: "153 summer days",
        rows: 153,
        code: AIR_QUALITY,
        answers: || answers(Describe, Number, Once, Two, "Ozone", "Month", &[], &[]),
    },
    Practice {
        frame: "students",
        kind: "Describe: categories",
        title: "How often students exercise, and whether they smoke",
        question: "How often do students exercise?",
        what: "237 students",
        rows: 237,
        code: STUDENTS,
        answers: || answers(Describe, Categories, Once, Two, "Exer", "Sex", &[], &[]),
    },
    Practice {
        frame: "ToothGrowth",
        kind: "Compare two groups",
        title: "Tooth growth in guinea pigs given vitamin C two ways",
        question: "Do teeth grow longer with orange juice than with vitamin tablets?",
        what: "60 guinea pigs",
        rows: 60,
        code: TOOTH,
        answers: || answers(Compare, Number, Once, Two, "len", "supp", &[], &[]),
    },
    Practice {
        frame: "PlantGrowth",
        kind: "Compare three or more groups",
        title: "Plant weight under a control and two treatments",
        question: "Does either treatment make plants grow heavier?",
        what: "30 plants",
        rows: 30,
        code: PLANTS,
        answers: || answers(Compare, Number, Once, More, "weight", "group", &[], &[]),
    },
    Practice {
        frame: "sleep_wide",
        kind: "Compare two measures on the same people",
        title: "Extra sleep on two sleeping drugs, the same people on both",
        question: "Which of two sleeping drugs gives more extra sleep?",
        what: "10 people who took both",
        rows: 10,
        code: SLEEP,
        answers: || {
            answers(
                Compare,
                Number,
                Repeated,
                Two,
                "drug1",
                "",
                &[],
                &[("second", "drug2"), ("cluster", "ID")],
            )
        },
    },
    Practice {
        frame: "birthwt",
        kind: "Compare groups: yes or no",
        title: "Low birth weight and the mother's smoking",
        question: "Are babies of mothers who smoke more often born small?",
        what: "189 births",
        rows: 189,
        code: BIRTHS,
        answers: || answers(Compare, YesNo, Once, Two, "low", "smoker", &[], &[]),
    },
    Practice {
        frame: "students",
        kind: "Compare groups: categories",
        title: "How often students exercise, men and women",
        question: "Do men and women exercise equally often?",
        what: "237 students",
        rows: 237,
        code: STUDENTS,
        answers: || answers(Compare, Categories, Once, Two, "Exer", "Sex", &[], &[]),
    },
    Practice {
        frame: "students",
        kind: "Compare groups: ordered categories",
        title: "How much students smoke, men and women",
        question: "Do men smoke more than women?",
        what: "237 students",
        rows: 237,
        code: STUDENTS,
        answers: || answers(Compare, Ordered, Once, Two, "Smoke", "Sex", &[], &[]),
    },
    Practice {
        frame: "InsectSprays",
        kind: "Compare groups: a count",
        title: "Insects left on plots after six sprays",
        question: "Which insect spray leaves the fewest insects?",
        what: "72 sprayed plots",
        rows: 72,
        code: INSECTS,
        answers: || answers(Compare, Count, Once, More, "count", "spray", &[], &[]),
    },
    Practice {
        frame: "lung",
        kind: "Compare groups: time until an event",
        title: "Survival with lung cancer, men and women",
        question: "Do men and women live equally long with lung cancer?",
        what: "228 patients",
        rows: 228,
        code: LUNG,
        answers: || {
            answers(
                Compare,
                Event,
                Once,
                Two,
                "time",
                "sex",
                &[],
                &[("event", "died")],
            )
        },
    },
    Practice {
        frame: "mtcars",
        kind: "Relate or predict: a number",
        title: "Fuel use, weight and power of cars",
        question: "Do heavier cars use more fuel?",
        what: "32 cars",
        rows: 32,
        code: CARS,
        answers: || answers(Relate, Number, Once, Two, "mpg", "wt", &["hp"], &[]),
    },
    Practice {
        frame: "birthwt",
        kind: "Relate or predict: yes or no",
        title: "Low birth weight, the mother's age, weight and smoking",
        question: "Can a mother's age, weight and smoking predict a small baby?",
        what: "189 births",
        rows: 189,
        code: BIRTHS,
        answers: || {
            answers(
                Relate,
                YesNo,
                Once,
                Two,
                "low",
                "smoker",
                &["age", "lwt"],
                &[],
            )
        },
    },
    Practice {
        frame: "iris",
        kind: "Relate or predict: categories",
        title: "Three kinds of iris flower and the size of their petals",
        question: "Can petal size tell three kinds of iris apart?",
        what: "150 flowers",
        rows: 150,
        code: IRIS,
        answers: || {
            answers(
                Relate,
                Categories,
                Once,
                Two,
                "Species",
                "Petal.Length",
                &["Sepal.Length"],
                &[],
            )
        },
    },
    Practice {
        frame: "students",
        kind: "Relate or predict: ordered categories",
        title: "How much students smoke, and how often they exercise",
        question: "Do students who exercise more smoke less?",
        what: "237 students",
        rows: 237,
        code: STUDENTS,
        answers: || answers(Relate, Ordered, Once, Two, "Smoke", "Exer", &["Sex"], &[]),
    },
    Practice {
        frame: "quine",
        kind: "Relate or predict: a count",
        title: "Days absent from school",
        question: "Which pupils miss the most days of school?",
        what: "146 pupils",
        rows: 146,
        code: SCHOOL,
        answers: || {
            answers(
                Relate,
                Count,
                Once,
                Two,
                "Days",
                "Eth",
                &["Sex", "Age"],
                &[],
            )
        },
    },
    Practice {
        frame: "lung",
        kind: "Relate or predict: time until an event",
        title: "Survival with lung cancer, by age and sex",
        question: "Do age and sex change how long people live with lung cancer?",
        what: "228 patients",
        rows: 228,
        code: LUNG,
        answers: || {
            answers(
                Relate,
                Event,
                Once,
                Two,
                "time",
                "age",
                &["sex"],
                &[("event", "died")],
            )
        },
    },
    Practice {
        frame: "birthwt",
        kind: "Explain a cause: a number",
        title: "Does the mother's smoking lower birth weight?",
        question: "Does a mother's smoking lower her baby's birth weight?",
        what: "189 births",
        rows: 189,
        code: BIRTHS,
        answers: || {
            answers(
                Cause,
                Number,
                Once,
                Two,
                "bwt",
                "smoke",
                &["age", "lwt", "race"],
                &[],
            )
        },
    },
    Practice {
        frame: "birthwt",
        kind: "Explain a cause: yes or no",
        title: "Does the mother's smoking make low birth weight more likely?",
        question: "Does a mother's smoking make a small baby more likely?",
        what: "189 births",
        rows: 189,
        code: BIRTHS,
        answers: || {
            answers(
                Cause,
                YesNo,
                Once,
                Two,
                "low",
                "smoke",
                &["age", "lwt", "race"],
                &[],
            )
        },
    },
    Practice {
        frame: "jaw",
        kind: "Measured more than once on the same people",
        title: "Jaw growth in 27 children, measured four times",
        question: "How fast do children's jaws grow, and do boys and girls differ?",
        what: "27 children, measured four times",
        rows: 108,
        code: JAW,
        answers: || {
            answers(
                Relate,
                Number,
                Repeated,
                Two,
                "distance",
                "age",
                &["sex"],
                &[("cluster", "child")],
            )
        },
    },
    Practice {
        frame: "bacteria",
        kind: "Measured more than once: yes or no",
        title: "Bacteria tests over 11 weeks, for 50 children",
        question: "Does the drug clear the infection over 11 weeks?",
        what: "50 children, tested over 11 weeks",
        rows: 220,
        code: BACTERIA,
        answers: || {
            answers(
                Relate,
                YesNo,
                Repeated,
                Two,
                "infected",
                "trt",
                &[],
                &[("cluster", "ID")],
            )
        },
    },
    Practice {
        frame: "seizures",
        kind: "Measured more than once: a count",
        title: "Seizures in 59 people, counted four times",
        question: "Does the drug lower the number of seizures?",
        what: "59 people, counted four times",
        rows: 236,
        code: SEIZURES,
        answers: || {
            answers(
                Relate,
                Count,
                Repeated,
                Two,
                "count",
                "trt",
                &["age"],
                &[("cluster", "subject")],
            )
        },
    },
    Practice {
        frame: "maths",
        kind: "Grouped, as pupils in schools",
        title: "Math scores of pupils in 160 schools",
        question: "Do pupils from better-off homes score higher in math?",
        what: "7,185 pupils in 160 schools",
        rows: 7185,
        code: MATHS,
        answers: || {
            answers(
                Relate,
                Number,
                Grouped,
                Two,
                "MathAch",
                "SES",
                &[],
                &[("cluster", "School")],
            )
        },
    },
    Practice {
        frame: "jaw",
        kind: "See change over time",
        title: "Jaw growth in 27 children, from age 8 to 14",
        question: "How do children's jaws grow from age 8 to 14?",
        what: "27 children",
        rows: 108,
        code: JAW,
        answers: || {
            answers(
                Time,
                Number,
                Repeated,
                Two,
                "distance",
                "",
                &[],
                &[("cluster", "child"), ("time", "age")],
            )
        },
    },
    Practice {
        frame: "passengers",
        kind: "One series over time",
        title: "Airline passengers each month, 1949 to 1960",
        question: "Did more people fly each year?",
        what: "144 months of airline passengers",
        rows: 144,
        code: PASSENGERS,
        answers: || {
            answers(
                Time,
                Number,
                Series,
                Two,
                "passengers",
                "",
                &[],
                &[("time", "month")],
            )
        },
    },
    Practice {
        frame: "apistrat",
        kind: "A survey with weights",
        title: "California school test scores, a weighted sample of schools",
        question: "Do schools with more pupils on free meals score lower?",
        what: "200 California schools, a weighted sample",
        rows: 200,
        code: SCHOOLS,
        answers: || {
            answers(
                Relate,
                Number,
                Survey,
                Two,
                "api00",
                "meals",
                &["ell"],
                &[("weights", "pw")],
            )
        },
    },
];

/// The example closest to the answers: the same way of collecting the data
/// first, then the same aim, outcome and number of groups.
pub fn for_answers(a: &Answers) -> Option<&'static Practice> {
    let score = |p: &Practice| {
        let b = (p.answers)();
        let mut s = 0;
        if b.design == a.design {
            s += 8;
        }
        if b.aim == a.aim {
            s += 4;
        }
        if b.outcome == a.outcome {
            s += 2;
        }
        if b.groups == a.groups {
            s += 1;
        }
        s
    };
    // the first of the best, so the list order breaks ties
    let mut best: Option<(&'static Practice, i32)> = None;
    for p in PRACTICE {
        let s = score(p);
        if best.is_none_or(|(_, b)| s > b) {
            best = Some((p, s));
        }
    }
    best.map(|(p, _)| p)
}

/// The questions Find data shows before "more questions": one of each kind
/// a beginner meets first, on data anyone can picture.
const SHOWN_FIRST: [&str; 6] = [
    "Compare two groups",
    "Explain a cause: a number",
    "Compare groups: a count",
    "Relate or predict: a number",
    "Compare groups: time until an event",
    "One series over time",
];

/// Every example in the order Find data lists them, and how many of them
/// show before "more questions".
pub fn in_question_order() -> (Vec<&'static Practice>, usize) {
    let first: Vec<&'static Practice> = SHOWN_FIRST
        .iter()
        .filter_map(|k| PRACTICE.iter().find(|p| p.kind == *k))
        .collect();
    let n = first.len();
    let rest = PRACTICE.iter().filter(|p| !SHOWN_FIRST.contains(&p.kind));
    (first.into_iter().chain(rest).collect(), n)
}

/// The example making `frame`.
fn by_frame(frame: &str) -> Option<&'static Practice> {
    PRACTICE.iter().find(|p| p.frame == frame)
}

/// The dialog's choices: each data frame once, in plain words.
const CHOICES: &[Opt] = &[
    Opt {
        value: "airquality",
        label: "Daily air quality in New York, with gaps (153 rows)",
    },
    Opt {
        value: "students",
        label: "How often students exercise, and whether they smoke (237 rows)",
    },
    Opt {
        value: "ToothGrowth",
        label: "Tooth growth in guinea pigs given vitamin C two ways (60 rows)",
    },
    Opt {
        value: "PlantGrowth",
        label: "Plant weight under a control and two treatments (30 rows)",
    },
    Opt {
        value: "sleep_wide",
        label: "Extra sleep on two sleeping drugs, the same people on both (10 rows)",
    },
    Opt {
        value: "birthwt",
        label: "Birth weight, and the mother's age, weight and smoking (189 rows)",
    },
    Opt {
        value: "InsectSprays",
        label: "Insects left on plots after six sprays (72 rows)",
    },
    Opt {
        value: "lung",
        label: "Survival with lung cancer (228 rows)",
    },
    Opt {
        value: "mtcars",
        label: "Fuel use, weight and power of cars (32 rows)",
    },
    Opt {
        value: "iris",
        label: "Three kinds of iris flower and the size of their petals (150 rows)",
    },
    Opt {
        value: "quine",
        label: "Days absent from school (146 rows)",
    },
    Opt {
        value: "jaw",
        label: "Jaw growth in 27 children, measured four times (108 rows)",
    },
    Opt {
        value: "bacteria",
        label: "Bacteria tests over 11 weeks, for 50 children (220 rows)",
    },
    Opt {
        value: "seizures",
        label: "Seizures in 59 people, counted four times (236 rows)",
    },
    Opt {
        value: "maths",
        label: "Math scores of pupils in 160 schools (7,185 rows)",
    },
    Opt {
        value: "passengers",
        label: "Airline passengers each month, 1949 to 1960 (144 rows)",
    },
];

const SURVEY_CHOICES: &[Opt] = &[Opt {
    value: "apistrat",
    label: "California school test scores, a weighted sample of schools (200 rows)",
}];

fn practice_code(a: &rcraft_rcodegen::dialog::Args, _: rcraft_rcodegen::dialog::Style) -> String {
    by_frame(a.choice("result"))
        .map(|p| p.code.to_string())
        .unwrap_or_default()
}

pub const PRACTICE_DATA: Spec = Spec {
    entry: "Practice data",
    menu: "File > Practice data",
    about: "Copy a data frame to practice a plan on into the workspace. Each comes with R (its \
            datasets package, or MASS, survival and nlme, which are installed with every R), and \
            R's help page on each says where it is from.",
    widgets: &[Widget::Choice {
        id: "result",
        label: "Data",
        options: CHOICES,
        default: "ToothGrowth",
        hint: "",
    }],
    needs: &[],
    styles: BASE,
    check: |_| Vec::new(),
    code: practice_code,
};

pub const PRACTICE_SURVEY: Spec = Spec {
    entry: "Practice survey data",
    menu: "Help > Find data",
    about: "Copy a survey sample with weights into the workspace, to practice a survey plan on. \
            It comes with the R package survey, which the survey dialogs need too.",
    widgets: &[Widget::Choice {
        id: "result",
        label: "Data",
        options: SURVEY_CHOICES,
        default: "apistrat",
        hint: "",
    }],
    needs: &["survey"],
    styles: BASE,
    check: |_| Vec::new(),
    code: practice_code,
};

/// The practice dialogs (reached from Plan my analysis and Find data).
pub const SPECS: &[&Spec] = &[&PRACTICE_DATA, &PRACTICE_SURVEY];

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plan::{self, Field};
    use rcraft_rcodegen::dialog::{Context, Style};

    fn no_data() -> Context {
        Context {
            dataset: "(practice)".into(),
            frames: Vec::new(),
            columns: Vec::new(),
        }
    }

    #[test]
    fn every_data_frame_is_a_choice_of_its_dialog_once_and_makes_itself() {
        for p in PRACTICE {
            let spec = p.step().spec;
            let Widget::Choice { options, .. } = &spec.widgets[0] else {
                panic!("a choice")
            };
            let hits: Vec<&Opt> = options.iter().filter(|o| o.value == p.frame).collect();
            assert_eq!(hits.len(), 1, "{}", p.frame);
            let mut v = spec.defaults(&no_data());
            v.set_text("result", p.frame);
            let code = spec
                .generate(&no_data(), &v, Style::Base)
                .unwrap_or_default();
            assert_eq!(code, p.code);
            assert!(code.starts_with(&format!("{} <- ", p.frame)), "{code}");
            assert!(hits[0]
                .label
                .ends_with(&format!("({} rows)", thousands(p.rows))));
        }
        for o in CHOICES.iter().chain(SURVEY_CHOICES) {
            assert!(by_frame(o.value).is_some(), "{}", o.value);
        }
    }

    #[test]
    fn only_the_survey_example_needs_a_package() {
        for p in PRACTICE {
            assert_eq!(p.needs_survey(), p.frame == "apistrat", "{}", p.frame);
            assert_eq!(p.step().spec.needs.is_empty(), !p.needs_survey());
        }
    }

    #[test]
    fn the_words_shown_are_plain() {
        for p in PRACTICE {
            for words in [p.kind, p.title, p.question, p.what] {
                assert!(!words.contains("::") && !words.contains('_'), "{words}");
            }
            assert!(p.question.ends_with('?'), "{}", p.question);
            // the short line says what the rows are, not that they are rows
            assert!(!p.what.contains("rows"), "{}", p.what);
        }
        let mut asked: Vec<&str> = PRACTICE.iter().map(|p| p.question).collect();
        asked.sort_unstable();
        asked.dedup();
        assert_eq!(asked.len(), PRACTICE.len(), "each question once");
        for o in CHOICES.iter().chain(SURVEY_CHOICES) {
            assert!(!o.label.contains("::") && !o.label.starts_with(o.value));
        }
    }

    #[test]
    fn find_data_lists_every_question_once_with_six_first() {
        let (all, first) = in_question_order();
        assert_eq!(first, 6);
        assert_eq!(all.len(), PRACTICE.len());
        assert_eq!(all[0].frame, "ToothGrowth");
        let mut kinds: Vec<&str> = all.iter().map(|p| p.kind).collect();
        kinds.sort_unstable();
        kinds.dedup();
        assert_eq!(kinds.len(), PRACTICE.len());
    }

    #[test]
    fn no_british_spellings_in_the_words_shown() {
        for p in PRACTICE {
            for words in [p.kind, p.title, p.question, p.what] {
                let w = words.to_lowercase();
                for b in ["practise", "maths", "colour", "behaviour", "centre"] {
                    assert!(!w.contains(b), "{words}");
                }
            }
        }
        for o in CHOICES.iter().chain(SURVEY_CHOICES) {
            assert!(!o.label.to_lowercase().contains("maths"), "{}", o.label);
        }
    }

    #[test]
    fn every_answer_finds_an_example_of_the_same_kind_where_there_is_one() {
        for p in PRACTICE {
            let a = (p.answers)();
            let found = for_answers(&a).map(|f| (f.answers)());
            let found = found.unwrap_or_default();
            assert_eq!(
                (found.aim, found.outcome, found.design),
                (a.aim, a.outcome, a.design),
                "{}",
                p.kind
            );
        }
        // every aim, outcome and design finds something of the same design
        for aim in Aim::ALL {
            for outcome in Outcome::ALL {
                for design in Design::ALL {
                    let a = Answers {
                        aim,
                        outcome,
                        design,
                        ..Answers::default()
                    };
                    let p = for_answers(&a).map(|p| (p.answers)().design);
                    assert_eq!(p, Some(design), "{aim:?} {outcome:?} {design:?}");
                }
            }
        }
    }

    #[test]
    fn each_examples_answers_fill_every_column_its_plan_asks_for() {
        for p in PRACTICE {
            let a = p.plan_answers();
            assert_eq!(a.size, Some(p.rows as u64));
            for f in a.fields() {
                let filled = match f {
                    Field::Y => !a.y.is_empty(),
                    Field::Event => !a.event.is_empty(),
                    Field::Second => !a.second.is_empty(),
                    Field::Cluster => !a.cluster.is_empty(),
                    Field::Time => !a.time.is_empty(),
                    Field::Weights => !a.weights.is_empty(),
                    // the main predictor and the others may be left out
                    Field::Group | Field::Others => true,
                };
                assert!(filled, "{}: {f:?}", p.kind);
            }
            let plan = plan::plan(&a, None);
            assert!(!plan.main.why.is_empty(), "{}", p.kind);
        }
    }
}
