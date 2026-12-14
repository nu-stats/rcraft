# Reading a linear model

After a linear model, Results shows its summary with links. A **Linear model** line names the outcome, the data and how many rows were used. Under it each term's name, the significance stars and the fit measures are links, and so are the numbers: click one and a card opens just above it, saying what it is and reading the number for this model in plain words. **R's printout** opens R's own table and text, with **Save as CSV**; **Copy table** takes R's own cells.

The links come with the summary of a model fitted by `lm()`, from **Statistics > Linear models > Linear model** or typed as `summary(fit)`. The cards are worked out on this computer from fixed rules and R's numbers; nothing is sent anywhere.

![A linear model's summary in Results: the terms, numbers, stars and fit measures are links](images/model-table.png)

## The table

- **The term**: the predictor's variable label when it has one (set with **Data > Variable label**), with R's name beside it; **(Intercept)** for the intercept.
- **Coefficient** (the estimate), **SE** (its standard error) and **t** as R printed them, cut to the decimals chosen in [Preferences](u-preferences). R's significance stars follow the standard error: click them for the exact p.
- **95% CI**: the 95% confidence interval, where the estimate is likely to be, as `confint()` gives it.

A term whose 95% interval reaches zero is drawn faded: a null finding at the 5% level. R², adjusted R², the residual standard error and the F test sit under the table as tiles.

## A card

![The card for weight: each of its numbers read for this model](images/model-card.png)

Each card has the same parts:

- its title, and beside it R's name and the model;
- the answer, in one bold line, for example "More weight, fewer miles per gallon.";
- a few numbers, each with one plain sentence;
- the raw numbers behind them (the standardized β, SE and t), in one gray line;
- a note after a dot: orange for a watch-out, green when all is well, gray for the line to report;
- **Let's ask Rocky**: the same numbers in a made-up scene from the film *Rocky* (1976), for a second way in;
- **Read more**: this page;
- **Elsewhere**: a page of UCLA's statistics consulting site, opened in your browser only when you click it (see [What RCraft sends](u-privacy));
- **Sources**, and **Copy citations**, which puts them on the clipboard.

The card sits just above what you clicked, which keeps an orange ring round it. **Esc**, or a click outside the card, closes it.

An exact p is written as a plain decimal, for example "p-value: 0.00036", never in scientific notation; below 0.00001 it is written "p-value: < .00001".

## Coefficients

A slope is the change in the outcome that goes with one unit more of the predictor, on average, with the other predictors held fixed. The card gives it per unit with its 95% range and the p-value; its gray line gives the raw numbers:

- **Standardized β**: the slope when both are measured in standard deviations, so predictors in different units can be compared. It is given for numeric predictors of a model with an intercept and no weights.
- **SE**: the standard error, how far the estimate would move from sample to sample, and the 95% interval.
- **t value**: how many standard errors the estimate is from zero.
- **p-value**: how often an estimate this far from zero would turn up if there were no link. It is not the chance the finding is wrong, nor how big the effect is.

A model of observational data shows an association, not proof of cause.

## Stars and p-values

R's stars only sort p into bins: `***` below 0.001, `**` below 0.01, `*` below 0.05 and `.` below 0.1. Click a term's stars for a card with the exact p of every term in the model. A paper reports the exact p (APA style: to two or three decimals, and p < .001 below that) rather than the stars.

## The intercept

The intercept is the outcome the line gives when every predictor is 0 (and each factor is at its first level). When 0 lies outside the data, it is not read on its own: it sets where the line sits. Centering the predictors (taking their means away) makes it the outcome of an average row; the card gives that number.

## Results that are not significant

A p above 0.05, with an interval that includes zero, means the data fit no link once the other predictors are held fixed. That is not proof of no link: with few rows a small one may be too small to see. It is usually reported as a null finding, with its size and interval, for example b = 1.62, 95% CI [−0.90, 4.13], t(28) = 1.32, p = .199, without reading the size.

## Measures of fit

- **R²**: the share of the differences in the outcome that the model accounts for. It never falls when a predictor is added, so it is not for comparing models.
- **Adjusted R²**: R² with a charge for each predictor; for comparing models with different numbers of predictors on the same rows.
- **Residual standard error**: the typical distance between a row's outcome and the line, in the outcome's units. Its card gives the row the model misses most, the middle half of the misses, and reads the typical miss next to the outcome's range.

A high R² does not mean the model is right or causal; look at the residuals too (**Objects > Model > Diagnostic plots**).

## The F test

The F test asks whether all the slopes are zero together. A small p says the predictors together tell you something about the outcome, but not which one. It is almost always small with real predictors, so it is rarely the finding a paper reports. To test one model against a larger one, use **Objects > Model > Compare models**.

## Model checks

Under the fit measures a **Model checks** line sums up how the model stands up to five checks: how many are fine, how many are worth a look, and how many come from the design. Click it for the full checks. They are worked out by R from fixed rules on the model you fitted (base R only, nothing installed); nothing is sent anywhere. They come with a model fitted by `lm()` without weights, when RCraft can find the model: the object you gave `summary()`, or the `lm()` call, which is run again only when all its arguments are plain names, formulas or numbers.

Each check is a chip with its test and what it found, in the same words for every check: fine, worth a look (with how many cases, for Cook's D), or comes from the design. Click a chip for its card. The card opens with the answer in one bold line ("The spread stays even. Nothing to fix.", or "The misses aren't bell-shaped. The p-values may be off."), then the exact p in plain words ("If the misses were bell-shaped, a result this far out would turn up about 1 time in 57."), or each term's VIF, or each case's Cook's distance. A check that is worth a look adds a **Try** line with the usual remedy. The test's statistic, degrees of freedom and rows are in the gray line. VIF and Cook's D are measures read against a cut, not tests, so they have no p. A **Let's ask Rocky** box puts the check into a scene from *Rocky* (1976).

Each card also shows the test's picture, drawn from the model you fitted (nothing is run again), and says what is in it and what that means:

- **Spread** and **Functional form**: the standardized residuals against the fitted values, with a line at 0. Look for a funnel (spread) or, for the form, the smooth curve drawn through the residuals: a U or an arch is a curve the straight line misses.
- **Normal residuals**: the normal Q–Q plot, the sorted residuals against what a normal curve gives, with a dashed line through their quartiles. Points that climb above the line at the upper right are a long upper tail; points that bend away at both ends are heavy tails.
- **Predictors not tangled**: a bar for each term's VIF, with the line at 5.
- **Cases that pull the line**: a bar for each row's Cook's distance, with the line at 4/n and the cases over it named.

- **Spread**: Breusch–Pagan, in Koenker's studentized form. A small p says the residuals spread out more for some fitted values than others.
- **Normal residuals**: Shapiro–Wilk (for 3 to 5,000 rows). A small p says the residuals stray from a normal curve.
- **Functional form**: Ramsey's RESET, with the squares and cubes of the fitted values. A small p says a straight line may be the wrong shape.
- **Predictors not tangled**: the variance inflation factor (VIF) of each term; for a term of several columns, such as a factor, the generalized VIF on the same scale. Over 5 is worth a look. When each term over 5 shares a variable with another (x beside its square, or x in an interaction), the tangle comes from the design.
- **Cases that pull the line**: Cook's distance, with the cases over 4/n named, the largest first.

A p below .05 is worth a look. The card reads the check for this model, and a serious check offers what **you could** do, each a command Results runs and shows with its R code:

- **Robust HC3 errors**: the same coefficients with standard errors that do not assume a constant spread (MacKinnon and White's HC3, written out in base R).
- **Bootstrap intervals**: 95% intervals from 2,000 resamples of the rows (seed 1), which do not assume normal residuals.
- **Try a curve**: the model with a square of each numeric predictor added, and the F test of the curve.
- **See how they correlate**: the correlations between the predictors.
- **Refit without them**: the model again without the cases that pull the line, beside the model with them.
- **Show them in Data**: a new data frame of those rows (named after the data, for example `mtcars_cases`), shown in Data.

**Mild and serious.** A check that is worth a look is called **mild** or **serious**, in the Model checks line, on its chip and on its card. A mild flag is past its cut but not far enough to change what the model says: its card explains it and where it would turn serious, and offers no other way to fit the model. A flag is serious at a p-value under .001 for a test, a VIF of 10 or more, a Cook's D over 1, fewer than 5 events for each predictor, Pearson's chi-square over its degrees of freedom of 2 or more, or any rows the model predicts with certainty. Only a serious flag shows **You could** steps and a **Try** link. When nothing is flagged the line says "all 5 fine: no problem found".

Under the chips, the **Assumptions** table has a row for each assumption: the check and its result, **why flagged** (a short phrase from this model's results, such as "a long upper tail" or "4 cases pull hard", or why not; click it for the card), what a failure does to the estimates and to the p-values, and, for a check that is worth a look, a **Try** link to the usual remedy. Its last row, independent rows, comes from the design (how the rows were collected), so no test on the residuals settles it and it has no Try link. **Objects > Model > Robust standard errors** names a variable whose groups hold related rows; a mixed model is the other usual answer.

A check is a prompt to look, not a verdict: with many rows a test flags departures too small to matter, and with few it can miss real ones. The cards draw up to 2,000 rows, evenly spread; **Objects > Model > Diagnostic plots** draws R's own plots of every row.

## Visualizations

Under the model checks a **Visualizations** shelf shows the tables and figures usually shown with a linear model, each drawn from the model you fitted. It needs what Model checks needs (the model saved as an object, as in `fit <- lm(...)`, then `summary(fit)`, or an `lm()` call whose arguments are plain names), and the predicted-outcome tiles also need the data frame to be in your workspace under the name the call uses. A tile whose figure the model cannot give is left off (a table of standardized β needs every predictor to be a plain number; a prediction needs every predictor to be one).

Click a tile to open its card: the figure, then the reading. The reading starts with the answer in one bold line, then two or three plain sentences with your numbers, then **How to read it** (a line or two on the figure), the technical numbers on one small gray line, and a **Let's ask Rocky** box: a made-up scene from *Rocky* (1976) that carries the same numbers, in case a picture in words helps. The readings are general explanations filled in with your model's numbers by fixed rules; no AI service writes them. Under the reading come the R it adds to your Script (in a box about six lines high that scrolls down and across), and the buttons **Add to Results** (which runs that R; a picture appears in the Graph tab and the code in the Script), **Save as PNG** and **Save as PDF** (you choose the file; the picture is drawn again onto it), **Copy R code** and, for a table or a prediction, a copy of its text (the table also has **Save as Word** and **Save as CSV**, below). The R is base R, so it runs in plain R as it stands.

- **Coefficient plot**: each slope with a line for its likely range (95%), the largest effect first. **Slopes on one scale** measures everything in the model, and the outcome, in typical changes (standard deviations; statisticians call this standardized β), so the lengths can be compared; **Slopes in their own units** shows R's numbers. A slope whose range reaches zero is drawn faded.
- **Predicted outcome**: the outcome along one predictor, with the others held at their means, and the 95% interval of the average at each setting. Choose the predictor in the card.
- **Residuals vs fitted**: the standardized residuals against the fitted values, with the smooth and the cases that pull the line named. It is the picture Model checks uses for the spread and the form.
- **Table for a paper**: b with stars (\* p < .05, \*\* p < .01, \*\*\* p < .001), SE and standardized β for each slope, with the note, in APA style. Copy table pastes as cells into Word. **Save as Word** writes the table to a .docx file (the title "Table 1" above it, the note below it); it uses the R packages flextable and officer, and if either is missing it says which and how to install it, and writes nothing. **Save as CSV** writes the same table to a .csv file with one more column, **p**, the exact p of each slope: a plain decimal to five places (0.00036), or "< .00001" below that, never scientific notation. The CSV is UTF-8 text (β and the minus sign are not plain ASCII); in Excel, open it with Data > From Text/CSV and choose UTF-8. Each one asks where to save, then runs base R or flextable code that goes into the Script and History like the rest, so you can run it in plain R.
- **What would it predict?**: a slider for each predictor, from its smallest to its largest value in the data. It gives the predicted outcome, the 95% interval of the average case at those settings and the wider interval for one case, and says when a setting is outside the data, where the straight line is only a guess.

The numbers are R's, sent with the summary (the coefficients' covariance and each predictor's range, besides what the cards use); the window draws from them, and the same predictions are what `predict()` gives. Nothing is sent anywhere.

## Compare models

To see which of several models fits better, **pin** each one and then compare them. Press **Pin** on the **Linear model** line of a model's summary (it keeps that model for the session; **Unpin** takes it out), then fit and pin another. Once something is pinned the line shows **Compare models (2) ›**. Click it and a card opens with the pinned models side by side. Pin needs what Model checks needs: the model saved as an object, as in `fit <- lm(...)` then `summary(fit)`, or an `lm()` call whose arguments are plain names. A pinned model is its call run again, so a name you later use for another model does not change a pin. Up to five models can be pinned. Logistic models can be pinned and compared too, with the likelihood-ratio test in place of the F test (see **Reading a logistic model**), but never alongside linear models.

The card shows, in a column for each model:

- each term's **estimate with R's stars** (\*\*\* p < .001, \*\* p < .01, \* p < .05, . p < .1) and its standard error in parentheses under it;
- **R²**, **adjusted R²**, **AIC**, **BIC** and the **rows used**. The lowest AIC and BIC and the highest adjusted R² are in color, when the comparison is valid.

Under the table a **Which fits better** verdict, in plain words from fixed rules, says three things:

- **Whether the rows used are the same.** AIC, BIC and the F test compare models fitted to the same rows. When a predictor is missing for some rows, a model that uses it drops them and is judged on different cases, so the verdict says the comparison is not valid, gives the number of rows each model used and how many rows every model can use, and calls no model better. **Compare on the rows they share** then fits each model again on the rows that have a value for every variable any of them uses (this needs the models to read one data frame by name); **Show the models as you fitted them** goes back. Models with different outcomes (`mpg` and `log(mpg)`) are not compared at all.
- **The F test, for nested models.** One model is nested in another when its columns lie inside the larger model's (it is the larger one with some terms taken out). R's `anova()` then gives the F test of each model against the next smaller one, and the verdict reads it: "F(1, 28) = 1.73, p-value: 0.19876", the exact p as a plain decimal, and "p-value: < .00001" below that. A p below .05 says the extra terms improve the fit by more than chance would; otherwise the smaller model is enough. With three or more models the tests are read up from the smallest and stop at the first that is not significant.
- **AIC and BIC, for any models on the same rows.** Lower is better. The verdict names the lowest and how far the others are from it: within 2 the models are about equally well supported, 2 to 10 the higher one is less well supported, over 10 it is essentially unsupported (Burnham and Anderson, 2002). When AIC and BIC choose different models, it says so: BIC charges more for each term, so it leans to the smaller model. Models that are not nested get no F test, only AIC and BIC.

A better fit is not a correct model: look at each model's Model checks, and choose by what the model is for.

**Add to Results** runs the R that compares them and adds it to your Script. It is base R, so it runs in plain R as it stands: it fits each model from its call, prints the coefficients and fit measures, and prints the F test with `anova()`. **Copy table** pastes the table as cells into Word, with the note on the stars, and **Copy R code** copies the code. The card's numbers are asked of R once, out of sight, by the same steps, each time the pins or the choice of rows change; they are R's own (`anova()`, `AIC()`, `BIC()`, `summary()`), not RCraft's. Nothing is sent anywhere. For models of other kinds, or to compare a model with others in the workspace by name, use **Objects > Model > Compare models**.
