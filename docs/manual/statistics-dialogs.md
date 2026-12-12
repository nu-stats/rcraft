# The Statistics menu

The Statistics menu holds the summaries, tests and models. Like the [Data menu](data-dialogs), each entry opens a dialog on the data frame shown in Variables, shows the R it will run, and runs nothing until you press **Run**. What R prints goes into Results; a table there has **Copy** and **Save as CSV** buttons.

![The Statistics menu with its Descriptives submenu open](images/menu-statistics.png)

A model dialog has a **Save the model as** box (`model` for a linear model): the fitted model stays in R's workspace under that name, and a name already in use is replaced. Rows missing any variable a model uses are left out.

In a linear model's summary, each term, number, star and fit measure is a link to a card that reads it for this model; see [Reading a linear model](u-reading-a-model). A logistic model's summary has the same links; see [Reading a logistic model](u-reading-a-logistic-model). So does a Poisson model's; see [Reading a Poisson model](u-reading-a-poisson-model).

![The Linear model dialog: mpg on wt and hp, with the R it will run](images/dialog-linear-model.png)

Some dialogs need an R package, which the dialog names, for example MASS for the negative binomial and ordinal models, plm for panel models, survey for survey data, lme4 for mixed models and metafor for meta-analysis. If it is not installed, the dialog offers to install it, and waits for your yes; see [Packages](packages).

## Plan my analysis

Not sure which test or model fits your question? **Statistics > Plan my analysis**, at the top of the menu, asks a few questions: what you want to find out (describe, compare groups, relate or predict, explain a cause, change over time), what kind of outcome you have (a number, yes or no, categories, ordered categories, a count, time until an event), how the data was collected (once per person, repeated on the same people, grouped as pupils in schools, a survey with weights, one series over time), and about how many rows and groups there are. With a data frame open, you pick its columns for each role; with none, the plan is still written and you choose the columns later.

**Make my plan** writes the plan:

- **Suggested**: the dialog to use and why, with the R it will run on your columns. **Open dialog** opens it with your columns already filled in; nothing runs until you press **Run**.
- **Simpler, or if the checks fail**: a second choice, often a rank test or a model with fewer assumptions.
- **Check first**: what to look at before and after, such as missing values, a box plot, the spread in each group, or the diagnostic plots; most have an **Open** button.
- **Keep in mind**: cautions drawn from your answers, for example few groups for a mixed model, few rows for each predictor, or what a model can and cannot say about cause.

**Practice first**, under the plan, gives a question to try your plan on, with data that fits your answers: for example "Do teeth grow longer with orange juice than with vitamin tablets?" (60 guinea pigs) for comparing two groups. Each comes with R. **Try it** opens **File > Practice data** with that data chosen; press **Run** and it is copied into the workspace, shown in Variables, and the plan is made again on its columns. There is one for every kind of question; **Find data** lists them all as questions. The survey example comes with the R package survey, which the survey dialogs need too.

**No data yet?** opens **Find data** (also on the Help menu): real places to get data, by topic, from world development and health indicators to national surveys, clinical records and finance. Each is marked by how it is reached: an **open download**, a **free sign-up**, an **application** (a project description, often a data use agreement or a short course; usually free), or a **fee** (often paid by your university). Public sources come first, restricted ones after. A source opens in your browser only when you click it; the list is built into RCraft, and terms change, so read each site's terms before you use its data. Find data shows a list to start from; [Data sources by subject](data-sources) has every source RCraft knows of.

**Keep this plan**, at the end of the plan, saves it as `plan.md` beside your script (or in R's working folder), as a plain text file anyone can read. Once it is kept:

- **A checklist.** Each step and check gets a **Done** box. A box ticks itself, with the date, when you run that dialog without an error. Tick one by hand for work done another way.
- **Changes from the plan.** A Statistics dialog you run that is not in the plan is listed here, with the date. Add a line on why with **Add note**, for example "used the log of income: it was very skewed".
- **Add to report** opens **Add text to report** with the plan written as a few short paragraphs, as you'd write it up once the work is done: "Does tooth length differ by supplement type? We planned to answer it with data on 60 guinea pigs." Then the method and what it shows, the checks and the fallback, any limit, and when the plan was written. It says what was planned, so it stays true whatever the results. A blank line in the text starts a new paragraph in the report. Nothing goes in until you press **Run**.
- **Export as a pre-registration** writes a Markdown file laid out like a short public document. A line with the date comes first, then the question as the title and one sentence on how you'll answer it. Then come what you expect, the data, how you'll answer it (numbered steps in the order you'll do them: the checks, the main analysis, the fallback, anything after), what this can't tell us (with the numbers worked out, such as "at least 30 here", and "a link, not a cause" or "a difference, not why") and the changes since you wrote it. Column names, menus and the R for the main analysis are kept for the end, under **For the record**. The parts only you can write, such as what you expect and where the data comes from, are short prompts in a quote block. For the practice data, RCraft says where it comes from for you. File it with a registry such as OSF before you analyze.
- **Plain words.** Under the column choices, each chosen column gets plain words for the plan and the report, such as "tooth length" for `len`. They come from the column's label when it has one, and you can type your own. The practice data comes with them filled in.


Plan my analysis opens on the kept plan the next time, and **File > Save project** takes `plan.md` with the project. An existing `plan.md` that RCraft did not write is never written over.

In Stata mode the plan also shows the Stata command, where Stata mode translates it. The plan is worked out on this computer from fixed rules; nothing is sent anywhere. It is a starting point, not a verdict: your field's conventions and your own judgment still decide.

## Descriptives

- **Summary statistics**: count, missing values, mean, standard deviation, minimum, quartiles and maximum, all together or split by a group.
- **Frequency table**: how many rows have each value, and what share that is.
- **Cross-tabulation**: counts for every pair of values of two variables, with shares and a chi-squared test if you want them.
- **Correlation**: how strongly pairs of number variables move together, with the number of rows each pair used.
- **Missing-data patterns**: how many values are missing in each variable, and which tend to be missing together.
- **Normality test**: the Shapiro-Wilk test of whether a number variable looks normal.

## Tests and intervals

One-sample, two-sample and paired t-tests; a test of proportions and the exact binomial test; Fisher's exact test; the Mann-Whitney, Wilcoxon signed-rank and Kruskal-Wallis tests, which compare by ranks; a test of equal variances; and agreement and reliability: Cohen's kappa for two raters, Fleiss' kappa for several, and intraclass correlations.

## Linear and generalized models

- **Linear models**: the linear model (least squares regression), one-way ANOVA with Tukey comparisons if you want them, and factorial ANOVA.
- **Generalized models**: logistic (a yes/no outcome), Poisson and negative binomial (counts), ordinal (ordered categories) and multinomial (unordered categories) models.

## More models

- **Panel models**: fixed-effects regression, and fixed-effects count or binary models; the classic panel estimators (within, random effects, between, pooled, first differences); the Hausman test; the dynamic panel model (GMM); panel instrumental variables; panel unit-root and serial-correlation tests.
- **Multivariate**: principal components, factor analysis, cluster analysis and discriminant analysis.
- **Resampling**: the bootstrap and permutation tests.
- **Bayesian regression**: a regression fitted by sampling its posterior (rstanarm).
- **Survival**: Kaplan-Meier curves, the log-rank test, the Cox model and the curves it predicts, the competing-risks model and parametric survival models.
- **Survey data**: means and totals, proportions and tables, ratios, quantiles and regression, with standard errors from the survey's design.
- **Instrumental variables**: two-stage least squares, and IV probit or tobit.
- **Selection models**: the Heckman selection model.
- **Treatment effects**: the effect of a 0/1 treatment estimated from observational data.
- **Structural equation model**, **Meta-analysis** and **Multivariate meta-analysis**.
- **Multilevel models**: linear, and logistic or Poisson, mixed models (lme4), and mixed models with glmmTMB.
- **Time series**: ARIMA models, autocorrelations, the unit-root test, exponential smoothing, vector autoregression and the time-series plot.
- **Machine learning model**: split the rows into training and test sets, fit a model with tidymodels, and score it on the test rows.

## After a model

Right-click a fitted model in the [Objects tab](data-and-properties) and open its **Model** menu. It offers what works for that kind of model, such as **Model fit**, **Compare models**, **Predicted values and residuals**, **Model diagnostics**, **Diagnostic plots**, **Robust standard errors**, **Test terms**, **Average marginal effects**, **Sums of squares (Type II/III)** and **Custom contrasts**. A Bayesian model has its own (posterior predictions, trace plots and checks, comparison by loo), a time-series model has **Forecast**, and **Model table** puts models side by side in one table for a [report](projects-and-reporting).

Each dialog's Help button says what every choice means. For the R functions behind them, see R's own help, for example [lm](help:lm) or [glm](help:glm).
