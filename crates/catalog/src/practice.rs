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
//! the plan is made from once its data frame is in, so "Open example" ends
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
        a
    }
}

/// 7185 as "7,185".
fn thousands(n: usize) -> String {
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
        rows: 153,
        code: AIR_QUALITY,
        answers: || answers(Describe, Number, Once, Two, "Ozone", "Month", &[], &[]),
    },
    Practice {
        frame: "students",
        kind: "Describe: categories",
        title: "How often students exercise, and whether they smoke",
        rows: 237,
        code: STUDENTS,
        answers: || answers(Describe, Categories, Once, Two, "Exer", "Sex", &[], &[]),
    },
    Practice {
        frame: "ToothGrowth",
        kind: "Compare two groups",
        title: "Tooth growth in guinea pigs given vitamin C two ways",
        rows: 60,
        code: TOOTH,
        answers: || answers(Compare, Number, Once, Two, "len", "supp", &[], &[]),
    },
    Practice {
        frame: "PlantGrowth",
        kind: "Compare three or more groups",
        title: "Plant weight under a control and two treatments",
        rows: 30,
        code: PLANTS,
        answers: || answers(Compare, Number, Once, More, "weight", "group", &[], &[]),
    },
    Practice {
        frame: "sleep_wide",
        kind: "Compare two measures on the same people",
        title: "Extra sleep on two sleeping drugs, the same people on both",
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
        rows: 189,
        code: BIRTHS,
        answers: || answers(Compare, YesNo, Once, Two, "low", "smoker", &[], &[]),
    },
    Practice {
        frame: "students",
        kind: "Compare groups: categories",
        title: "How often students exercise, men and women",
        rows: 237,
        code: STUDENTS,
        answers: || answers(Compare, Categories, Once, Two, "Exer", "Sex", &[], &[]),
    },
    Practice {
        frame: "students",
        kind: "Compare groups: ordered categories",
        title: "How much students smoke, men and women",
        rows: 237,
        code: STUDENTS,
        answers: || answers(Compare, Ordered, Once, Two, "Smoke", "Sex", &[], &[]),
    },
    Practice {
        frame: "InsectSprays",
        kind: "Compare groups: a count",
        title: "Insects left on plots after six sprays",
        rows: 72,
        code: INSECTS,
        answers: || answers(Compare, Count, Once, More, "count", "spray", &[], &[]),
    },
    Practice {
        frame: "lung",
        kind: "Compare groups: time until an event",
        title: "Survival with lung cancer, men and women",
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
        rows: 32,
        code: CARS,
        answers: || answers(Relate, Number, Once, Two, "mpg", "wt", &["hp"], &[]),
    },
    Practice {
        frame: "birthwt",
        kind: "Relate or predict: yes or no",
        title: "Low birth weight, the mother's age, weight and smoking",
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
        rows: 237,
        code: STUDENTS,
        answers: || answers(Relate, Ordered, Once, Two, "Smoke", "Exer", &["Sex"], &[]),
    },
    Practice {
        frame: "quine",
        kind: "Relate or predict: a count",
        title: "Days absent from school",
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
        title: "Maths scores of pupils in 160 schools",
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
        label: "Maths scores of pupils in 160 schools (7,185 rows)",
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
    about: "Copy a data frame to practise a plan on into the workspace. Each comes with R (its \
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
    about: "Copy a survey sample with weights into the workspace, to practise a survey plan on. \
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
            for words in [p.kind, p.title] {
                assert!(!words.contains("::") && !words.contains('_'), "{words}");
            }
        }
        for o in CHOICES.iter().chain(SURVEY_CHOICES) {
            assert!(!o.label.contains("::") && !o.label.starts_with(o.value));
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
