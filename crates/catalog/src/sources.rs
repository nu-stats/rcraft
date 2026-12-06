//! Help > Find data, also "No data yet?" in Plan my analysis (P8.6b): a fixed
//! list of real places to get data, by topic, each marked by how it is
//! reached: open download, a free sign-up, an application, or a fee. The list
//! is data only; RCraft fetches nothing from these sites, and a link opens in
//! the browser only when the user clicks it. The descriptions are RCraft's own
//! words. Terms change, so every note says where the terms are and the window
//! says to read them before using the data.

/// How a source is reached, from the easiest.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Access {
    /// Download without an account.
    Open,
    /// A free account and agreeing to the terms of use.
    SignUp,
    /// A project application, a data use agreement, training or ethics
    /// approval; usually free.
    Application,
    /// A paid licence or subscription, often through a university.
    Fee,
}

impl Access {
    pub const ALL: [Access; 4] = [
        Access::Open,
        Access::SignUp,
        Access::Application,
        Access::Fee,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Access::Open => "Open download",
            Access::SignUp => "Free sign-up",
            Access::Application => "Application",
            Access::Fee => "Fee",
        }
    }

    pub fn meaning(self) -> &'static str {
        match self {
            Access::Open => "Download now, no account needed",
            Access::SignUp => "Make a free account and agree to the terms of use",
            Access::Application => {
                "Apply with a project description; often a data use agreement, a short \
                 training course or ethics approval. Usually free, and takes days to months"
            }
            Access::Fee => "A paid licence or subscription, often through your university",
        }
    }

    /// Public (anyone may get it, perhaps after a free sign-up) or restricted.
    pub fn is_public(self) -> bool {
        matches!(self, Access::Open | Access::SignUp)
    }
}

/// What a source is mostly about.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Topic {
    Economics,
    Health,
    Education,
    Society,
    Population,
    Environment,
    MachineLearning,
    Many,
}

impl Topic {
    pub const ALL: [Topic; 8] = [
        Topic::Economics,
        Topic::Health,
        Topic::Education,
        Topic::Society,
        Topic::Population,
        Topic::Environment,
        Topic::MachineLearning,
        Topic::Many,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Topic::Economics => "Economics and finance",
            Topic::Health => "Health and medicine",
            Topic::Education => "Education",
            Topic::Society => "Society and politics",
            Topic::Population => "Population and work",
            Topic::Environment => "Environment and climate",
            Topic::MachineLearning => "Machine learning",
            Topic::Many => "Many fields",
        }
    }
}

/// One place to get data.
#[derive(Debug)]
pub struct Source {
    pub name: &'static str,
    /// The site's front page (opened only on a click).
    pub url: &'static str,
    pub topics: &'static [Topic],
    /// How it is reached; more than one when a site has tiers, easiest first.
    pub access: &'static [Access],
    /// What is there, in a sentence.
    pub what: &'static str,
    /// How to get it and the terms, in a sentence.
    pub terms: &'static str,
}

impl Source {
    /// The easiest way in.
    pub fn easiest(&self) -> Access {
        self.access.iter().copied().min().unwrap_or(Access::Fee)
    }

    /// Anyone can get at least part of it (perhaps after a free sign-up).
    pub fn is_public(&self) -> bool {
        self.easiest().is_public()
    }

    pub fn has_topic(&self, t: Topic) -> bool {
        self.topics.contains(&t)
    }

    pub fn has_access(&self, a: Access) -> bool {
        self.access.contains(&a)
    }

    /// The access marks in words, for example "Open download, Application".
    pub fn access_label(&self) -> String {
        let labels: Vec<&str> = self.access.iter().map(|a| a.label()).collect();
        labels.join(", ")
    }

    /// Whether the name, the description or a topic contains `text` (any
    /// case); empty text matches every source.
    pub fn matches(&self, text: &str) -> bool {
        let t = text.trim().to_lowercase();
        if t.is_empty() {
            return true;
        }
        self.name.to_lowercase().contains(&t)
            || self.what.to_lowercase().contains(&t)
            || self
                .topics
                .iter()
                .any(|x| x.label().to_lowercase().contains(&t))
    }
}

/// The sources shown for a topic (`None`: every topic), an access mark
/// (`None`: any) and search text, public ones first, then by name.
pub fn find(topic: Option<Topic>, access: Option<Access>, text: &str) -> Vec<&'static Source> {
    let mut out: Vec<&'static Source> = SOURCES
        .iter()
        .filter(|s| topic.is_none_or(|t| s.has_topic(t)))
        .filter(|s| access.is_none_or(|a| s.has_access(a)))
        .filter(|s| s.matches(text))
        .collect();
    out.sort_by_key(|s| (s.easiest(), s.name.to_lowercase()));
    out
}

use Access::{Application, Fee, Open, SignUp};
use Topic::{
    Economics, Education, Environment, Health, MachineLearning, Many, Population, Society,
};

pub const SOURCES: &[Source] = &[
    // open download
    Source {
        name: "World Bank Open Data",
        url: "https://data.worldbank.org",
        topics: &[Economics, Population],
        access: &[Open],
        what: "Development indicators for every country by year: income, poverty, \
               health, education, trade (the World Development Indicators).",
        terms: "Download as CSV or Excel. Most data is under CC BY 4.0: cite the World Bank.",
    },
    Source {
        name: "Our World in Data",
        url: "https://ourworldindata.org",
        topics: &[Many, Health, Environment],
        access: &[Open],
        what: "Country-by-year data behind its charts on health, energy, climate, \
               poverty and more, with the original source named.",
        terms: "Each chart has a CSV download. Its own work is CC BY 4.0; data from \
                others keeps its source's terms.",
    },
    Source {
        name: "OECD Data Explorer",
        url: "https://data-explorer.oecd.org",
        topics: &[Economics, Education, Society],
        access: &[Open],
        what: "Statistics for OECD countries: economy, jobs, taxes, health, and \
               education, including the PISA results of 15-year-olds.",
        terms: "Download from the explorer; PISA student files are on the OECD's PISA \
                pages. Cite the OECD; terms on the site.",
    },
    Source {
        name: "Eurostat",
        url: "https://ec.europa.eu/eurostat/data/database",
        topics: &[Economics, Population, Society],
        access: &[Open],
        what: "Official statistics for the European Union and its regions: economy, \
               population, labour, living conditions.",
        terms: "Download tables as CSV or Excel. Reuse is allowed with the source \
                acknowledged.",
    },
    Source {
        name: "FRED (Federal Reserve Bank of St. Louis)",
        url: "https://fred.stlouisfed.org",
        topics: &[Economics],
        access: &[Open],
        what: "Hundreds of thousands of economic time series: GDP, inflation, \
               interest rates, unemployment, many countries.",
        terms: "Download any series as CSV. Some series belong to other owners with \
                their own terms, shown on the series page.",
    },
    Source {
        name: "U.S. Bureau of Labor Statistics",
        url: "https://www.bls.gov/data/",
        topics: &[Economics, Population],
        access: &[Open],
        what: "U.S. jobs, wages, prices (the CPI), productivity and time use.",
        terms: "Download tables and series. U.S. government work, free to use; cite BLS.",
    },
    Source {
        name: "U.S. Census Bureau",
        url: "https://data.census.gov",
        topics: &[Population, Economics],
        access: &[Open],
        what: "The American Community Survey and the census: population, income, \
               housing, commuting, down to small areas.",
        terms: "Download tables, or person-level files for the ACS. U.S. government \
                work, free to use.",
    },
    Source {
        name: "UK Office for National Statistics",
        url: "https://www.ons.gov.uk",
        topics: &[Population, Economics, Health],
        access: &[Open],
        what: "UK official statistics: population, economy, labour market, health, \
               crime.",
        terms: "Download tables. Most is under the Open Government Licence: cite the ONS.",
    },
    Source {
        name: "NHANES (CDC)",
        url: "https://www.cdc.gov/nchs/nhanes/",
        topics: &[Health],
        access: &[Open],
        what: "The U.S. health and nutrition survey: interviews, physical exams and lab \
               tests on a national sample, with survey weights.",
        terms: "Download the files for each cycle. U.S. government work, free to use. \
                Analyse with the survey weights (Statistics > Survey data).",
    },
    Source {
        name: "BRFSS (CDC)",
        url: "https://www.cdc.gov/brfss/",
        topics: &[Health],
        access: &[Open],
        what: "A yearly U.S. telephone survey of health behaviours and conditions, by \
               state, with survey weights.",
        terms: "Download each year's file. U.S. government work, free to use.",
    },
    Source {
        name: "WHO Global Health Observatory",
        url: "https://www.who.int/data/gho",
        topics: &[Health],
        access: &[Open],
        what: "Health indicators for every country: mortality, disease, health \
               services, risk factors.",
        terms: "Download indicators as CSV. Terms on the site (non-commercial reuse \
                with the WHO cited).",
    },
    Source {
        name: "NCES public-use files",
        url: "https://nces.ed.gov",
        topics: &[Education],
        access: &[Open, Application],
        what: "U.S. education data: schools and colleges (IPEDS, the Common Core of \
               Data) and student surveys followed over years.",
        terms: "Public-use files download freely; the detailed restricted-use files \
                need an institutional licence and a security plan.",
    },
    Source {
        name: "General Social Survey (NORC)",
        url: "https://gss.norc.org",
        topics: &[Society],
        access: &[Open],
        what: "U.S. attitudes and behaviours asked of adults since 1972, many questions \
               repeated over the years.",
        terms: "Download the cumulative file in Stata or SPSS format. Cite the GSS; \
                terms on the site.",
    },
    Source {
        name: "NOAA Climate Data Online",
        url: "https://www.ncei.noaa.gov/cdo-web/",
        topics: &[Environment],
        access: &[Open],
        what: "Weather station records: daily and monthly temperature, rain, snow, \
               worldwide.",
        terms: "Order or download by station and date. U.S. government work, free to use.",
    },
    Source {
        name: "UCI Machine Learning Repository",
        url: "https://archive.ics.uci.edu",
        topics: &[MachineLearning],
        access: &[Open],
        what: "Hundreds of data sets for classification and prediction, many small and \
               well documented.",
        terms: "Download each data set. Most are under CC BY 4.0; each page gives its \
                licence.",
    },
    Source {
        name: "Harvard Dataverse",
        url: "https://dataverse.harvard.edu",
        topics: &[Many],
        access: &[Open],
        what: "Data shared by researchers with their papers, in every field; good for \
               repeating a published analysis.",
        terms: "Most files download without an account. The licence is set by each \
                data set (often CC0); read it on the data set's page.",
    },
    Source {
        name: "OSF (Open Science Framework)",
        url: "https://osf.io",
        topics: &[Many],
        access: &[Open],
        what: "Projects shared by researchers, often with data, code and \
               pre-registrations.",
        terms: "Public projects download freely; each project chooses its licence.",
    },
    Source {
        name: "Data.gov",
        url: "https://data.gov",
        topics: &[Many],
        access: &[Open],
        what: "A catalogue of U.S. government data sets from many agencies.",
        terms: "Search, then download from the agency. Terms are set by each data set.",
    },
    // free sign-up
    Source {
        name: "IPUMS",
        url: "https://www.ipums.org",
        topics: &[Population, Economics, Health],
        access: &[SignUp],
        what: "Census and survey microdata made consistent over time and countries: \
               U.S. census and CPS, international censuses, health surveys.",
        terms: "Free account; choose the variables and download an extract. Do not \
                pass the data on, and cite IPUMS.",
    },
    Source {
        name: "European Social Survey",
        url: "https://www.europeansocialsurvey.org",
        topics: &[Society],
        access: &[SignUp],
        what: "Attitudes, values and behaviour in European countries, asked every two \
               years since 2002.",
        terms: "Free account on the data portal. Free for non-commercial use; terms on \
                the site.",
    },
    Source {
        name: "American National Election Studies",
        url: "https://electionstudies.org",
        topics: &[Society],
        access: &[SignUp],
        what: "U.S. voters' opinions and votes around each presidential election since \
               1948.",
        terms: "Free registration and agreeing to the terms of use; cite the ANES.",
    },
    Source {
        name: "Panel Study of Income Dynamics",
        url: "https://psidonline.isr.umich.edu",
        topics: &[Economics, Population],
        access: &[SignUp, Application],
        what: "U.S. families followed every year or two since 1968: income, work, \
               wealth, health.",
        terms: "Public files after a free registration; restricted files (such as \
                detailed places) need a contract.",
    },
    Source {
        name: "Copernicus Climate Data Store",
        url: "https://cds.climate.copernicus.eu",
        topics: &[Environment],
        access: &[SignUp],
        what: "Climate records and reanalyses for the whole globe: temperature, rain, \
               wind, by hour or month.",
        terms: "Free account; accept each data set's licence before downloading.",
    },
    Source {
        name: "Kaggle Datasets",
        url: "https://www.kaggle.com/datasets",
        topics: &[MachineLearning, Many],
        access: &[SignUp],
        what: "Data sets shared by users and competitions, on almost anything.",
        terms: "Free account to download. Quality and licence vary: check each data \
                set's source and licence.",
    },
    // tiers, from open to application
    Source {
        name: "UK Data Service",
        url: "https://ukdataservice.ac.uk",
        topics: &[Society, Economics, Health],
        access: &[Open, SignUp, Application],
        what: "UK surveys and studies: the Labour Force Survey, birth cohorts, \
               Understanding Society, censuses.",
        terms: "Three levels: open data; safeguarded data after a free registration \
                and licence; controlled data by application and training.",
    },
    Source {
        name: "ICPSR",
        url: "https://www.icpsr.umich.edu",
        topics: &[Society, Many],
        access: &[SignUp, Application],
        what: "A large archive of social-science studies, including the public-use \
               files of Add Health and many government surveys.",
        terms: "Most files need a free login, some a member university; restricted \
                files need an application. Terms are set by each study.",
    },
    // application
    Source {
        name: "DHS Program",
        url: "https://dhsprogram.com",
        topics: &[Health, Population],
        access: &[Application],
        what: "Demographic and Health Surveys in over 90 countries: births, child \
               health, nutrition, HIV.",
        terms: "Register and describe your project; approval is usually quick and free.",
    },
    Source {
        name: "MIMIC-IV (PhysioNet)",
        url: "https://physionet.org/content/mimiciv/",
        topics: &[Health, MachineLearning],
        access: &[Application],
        what: "Records of hospital and intensive-care patients, with personal details \
               removed.",
        terms: "Free, after a PhysioNet account, a short online course on research with \
                human data, and signing a data use agreement.",
    },
    Source {
        name: "SEER (National Cancer Institute)",
        url: "https://seer.cancer.gov/data/",
        topics: &[Health],
        access: &[Application],
        what: "U.S. cancer cases: incidence, stage, treatment and survival.",
        terms: "Request access and sign a data use agreement; free.",
    },
    Source {
        name: "Add Health (restricted files)",
        url: "https://addhealth.cpc.unc.edu",
        topics: &[Health, Society],
        access: &[Application, Fee],
        what: "U.S. teenagers from 1994 followed into adulthood: health, family, \
               school, friends, biomarkers.",
        terms: "The public-use files are at ICPSR. The full files need a contract, \
                ethics approval and a fee.",
    },
    Source {
        name: "Federal Statistical Research Data Centers",
        url: "https://www.census.gov/about/adrm/fsrdc.html",
        topics: &[Many, Economics],
        access: &[Application],
        what: "Confidential U.S. agency data (Census, health, labour) used in secure \
               rooms.",
        terms: "Submit a project proposal; work happens at a secure site, and some \
                centres charge fees.",
    },
    Source {
        name: "CMS data through ResDAC",
        url: "https://resdac.org",
        topics: &[Health],
        access: &[Application, Fee],
        what: "U.S. Medicare and Medicaid claims for research.",
        terms: "Identifiable files need an application, a data use agreement and fees. \
                CMS public-use files are open on data.cms.gov.",
    },
    Source {
        name: "UK Biobank",
        url: "https://www.ukbiobank.ac.uk",
        topics: &[Health],
        access: &[Application, Fee],
        what: "Half a million UK adults: health records, genetics, imaging, lifestyle.",
        terms: "Researchers register, apply with a project, and pay an access fee.",
    },
    // fee
    Source {
        name: "WRDS (Wharton Research Data Services)",
        url: "https://wrds-www.wharton.upenn.edu",
        topics: &[Economics],
        access: &[Fee],
        what: "Finance and accounting data such as stock prices (CRSP) and company \
               accounts (Compustat).",
        terms: "Through your university's subscription; ask your library.",
    },
];

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn every_source_is_complete_and_named_once() {
        let mut names = HashSet::new();
        let mut urls = HashSet::new();
        for s in SOURCES {
            assert!(names.insert(s.name), "{} twice", s.name);
            assert!(urls.insert(s.url), "{} twice", s.url);
            assert!(s.url.starts_with("https://"), "{}: {}", s.name, s.url);
            assert!(!s.url.contains(char::is_whitespace), "{}", s.name);
            assert!(!s.topics.is_empty(), "{} has no topic", s.name);
            assert!(!s.access.is_empty(), "{} has no access", s.name);
            let mut sorted = s.access.to_vec();
            sorted.sort();
            sorted.dedup();
            assert_eq!(sorted, s.access, "{}: easiest first, once each", s.name);
            for text in [s.what, s.terms] {
                assert!(text.ends_with('.'), "{}: {text}", s.name);
                assert!(!text.contains("  "), "{}: {text}", s.name);
                assert!(text.len() < 220, "{}: too long", s.name);
            }
        }
    }

    #[test]
    fn every_topic_has_a_public_source_and_every_mark_is_used() {
        for t in Topic::ALL {
            assert!(
                SOURCES.iter().any(|s| s.has_topic(t) && s.is_public()),
                "{} has no public source",
                t.label()
            );
        }
        for a in Access::ALL {
            assert!(SOURCES.iter().any(|s| s.has_access(a)), "{}", a.label());
        }
    }

    #[test]
    fn find_filters_and_puts_public_first() {
        let all = find(None, None, "");
        assert_eq!(all.len(), SOURCES.len());
        let first_restricted = all.iter().position(|s| !s.is_public());
        if let Some(i) = first_restricted {
            assert!(all[i..].iter().all(|s| !s.is_public()));
        }
        let health = find(Some(Topic::Health), None, "");
        assert!(health.iter().all(|s| s.has_topic(Topic::Health)));
        assert!(health.iter().any(|s| s.name.starts_with("NHANES")));
        let fee = find(None, Some(Access::Fee), "");
        assert!(fee.iter().all(|s| s.has_access(Access::Fee)));
        assert!(fee.iter().any(|s| s.name.starts_with("WRDS")));
        assert!(!find(None, None, "  census ").is_empty());
        assert!(find(None, None, "IPUMS").iter().any(|s| s.name == "IPUMS"));
        assert!(find(None, None, "zzzz no such thing").is_empty());
    }

    #[test]
    fn marks_read_in_order() {
        let uk = SOURCES
            .iter()
            .find(|s| s.name == "UK Data Service")
            .map(|s| s.access_label());
        assert_eq!(
            uk.as_deref(),
            Some("Open download, Free sign-up, Application")
        );
        assert!(Access::Open.is_public() && Access::SignUp.is_public());
        assert!(!Access::Application.is_public() && !Access::Fee.is_public());
    }

    #[test]
    fn hostile_search_text_does_not_crash() {
        for t in ["", " ", "\u{0}", "ÄÖ💥", &"x".repeat(10_000), "(.*"] {
            let _ = find(None, None, t);
        }
    }
}
