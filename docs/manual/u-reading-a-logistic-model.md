# Reading a logistic model

After a logistic model, Results shows its summary with links, as it does for a [linear model](u-reading-a-model). A **Logistic model** line names the outcome, which of its two values the model gives the chance of, the data and how many rows were used. Under it each term's name, the significance stars, the numbers and the fit measures are links: click one and a card opens just above it. **R's printout** opens R's own table and text; **Copy table** takes R's own cells.

The links come with the summary of a model fitted by `glm(..., family = binomial)` with the logit link (the usual one), from **Statistics > Generalized models > Logistic model** or typed as `summary(fit)`. Other links (probit, complementary log-log) and other families show R's table without the links. The cards are worked out on this computer from fixed rules and R's numbers; nothing is sent anywhere.

A card is a general explanation of the number you clicked, with this model's numbers filled in. It does not judge the model for you: what the numbers mean for your question is yours to decide.

![A logistic model's summary in Results: the terms, numbers, stars and fit measures are links](images/logit-table.png)

## The table

- **The term**: the predictor's variable label when it has one, with R's name beside it; **(Intercept)** for the intercept.
- **Log odds** (the estimate), **SE** (its standard error) and **z** as R printed them, cut to the decimals chosen in [Preferences](u-preferences). R's significance stars follow the standard error: click them for the exact p.
- **Odds ratio**: the estimate raised to e. The intercept has none: raised to e it is odds, not a ratio, and its card reads it.
- **95% CI**: the 95% interval of the odds ratio. It is the Wald interval, the estimate ± 1.96 standard errors raised to e, which agrees with z and p. R's `confint()`, which the Logistic model dialog prints under the summary, gives profile-likelihood intervals instead; they can differ a little, more so with few rows.

A term whose interval includes 1 (no change in the odds) is drawn faded: a null finding at the 5% level. The deviance, AIC, McFadden's R², the likelihood-ratio test and the rows used sit under the table as tiles.

## A card

![The card for horsepower: each of its numbers, with this model's numbers filled in](images/logit-card.png)

A card has the same parts as a linear model's: the answer in one bold line ("More horsepower, more likely manual."), a few numbers with one plain sentence each, the raw numbers (log odds, SE, z) in one gray line, notes after a dot, a **Let's ask Rocky** box, **Read more** (this page), **Elsewhere** (a page of UCLA's statistics consulting site, opened in your browser only when you click it; see [What RCraft sends](u-privacy)), and **Sources** with **Copy citations**. An exact p is a plain decimal, "p-value: 0.04091", or "p-value: < .00001" below that.

## Coefficients and odds ratios

A logistic model predicts the log odds that the outcome is "yes": for a 0/1 outcome, that it is 1; for a factor, that it is its second level; for text, the second in alphabetical order. A coefficient is the change in those log odds that goes with one unit more of the predictor, with the other predictors held fixed.

- **Odds ratio**: the coefficient raised to e. The odds are multiplied by it for each unit more of the predictor: 1.04 means 4% higher odds, 0.5 halves them, 1 is no change.
- **Odds, not probabilities**: doubling the odds does not double the probability. How far the probability moves depends on where it starts.
- **Per unit**: a coefficient is per one unit of its predictor. When the odds ratio per unit is very close to 1 (a tiny effect, such as 1.04 per horsepower), the card reminds you that a larger amount (per 10, 100 or 1,000) can make it more intuitive; when it is very far from 1 (such as 0.00031 per 1,000 lb), a smaller amount.
- **The divide-by-4 rule**: a coefficient divided by 4 is the most one unit can move the probability, a move that happens only near 50% (Gelman and Hill, 2007). The card gives it for a numeric predictor when it is under 100 points.
- **SE**, **z value** and **p-value**: as in a linear model, with z in place of t.

A model of observational data shows an association, not proof of cause.

## Stars and p-values

R's stars sort p into bins: `***` below 0.001, `**` below 0.01, `*` below 0.05 and `.` below 0.1. Click a term's stars for the exact p of every term. A paper reports the exact p, and usually the odds ratio with its interval: OR = 1.04, 95% CI [1.00, 1.07], z = 2.04, p = .041.

## The intercept

The intercept is the log odds of "yes" when every predictor is 0. Raised to e it is the odds then, and the card gives it as a probability. When 0 lies outside the data it only places the curve. Centering the predictors makes it the log odds for a row at their means; the card gives that number and its probability.

## Results that are not significant

A p above 0.05, with an odds ratio interval that includes 1, means these rows do not show a link once the other predictors are held fixed. That is not proof of no link. It is usually reported as a null finding, with its odds ratio and interval, without reading the size.

## Deviance and AIC

- **Deviance**: how far the predicted probabilities are from the outcomes, summed over the rows (for 0/1 rows, −2 times the log likelihood). It has no scale of its own; it is read against the **null deviance**, the intercept alone, or between models fitted to the same rows.
- **AIC**: −2 times the log likelihood plus 2 for each number estimated. Lower is better, only between models of the same outcome on the same rows; a difference under about 2 is usually read as small.

## Pseudo R²

**McFadden's R²** says how much the predictors cut the misfit, compared with a model with none. It is not the R² from OLS: it is not the % of variance explained, and it runs much lower. 0.2 to 0.4 is already an excellent fit (McFadden, 1979); the card says "An excellent fit" from 0.2 and "A modest fit" below it. Other pseudo R²s (Cox and Snell, Nagelkerke, Tjur) give other numbers for the same model, so a paper names the one it reports. It is given when RCraft can see the model's outcome as rows of 0 and 1: the model named in `summary(fit)`, or a `glm()` call of plain names that can be run again.

## The likelihood-ratio test

The drop from the null deviance to the residual deviance, tested as a chi-square on as many degrees of freedom as there are coefficients beyond the intercept. It asks whether the predictors together fit better than the intercept alone, as the F test does for a linear model. It is usually reported as χ²(2, N = 32) = 33.17, p < .001.

## Rows used

How many rows the model was fitted to, and how many were left out for a missing value. When RCraft can see the outcome, the card also gives how many rows are "yes", and how many rows of the rarer outcome there are for each coefficient: a common rule of thumb asks for about 10 (Peduzzi and others, 1996), and later work finds it can often be relaxed (Vittinghoff and McCulloch, 2007).

## Model checks

Under the tiles, a **Model checks** line sums up the checks of a logistic model: how many are worth a look and how many are fine. Click it for a chip per check and the assumptions table. Each check reads a number against a usual cut, worked out by fixed rules in base R; it is a tool for you to read, and whether a flagged number matters for your question is yours to judge. The checks come when RCraft can see the fitted model (the object named in `summary(fit)`, or a `glm()` call of plain arguments) and its outcome is rows of 0 and 1 without weights.

Each check's card opens with the answer in one bold line, such as "2 cases pull the fit hard: Toyota Corona and Mazda RX4 Wag.", adds a **Try** line when the check is serious, puts the test's own numbers in one gray line, and ends with a **Let's ask Rocky** box.

![A logistic model's checks: a chip per check, and the assumptions table](images/logit-checks.png)

- **Separation** (fitted 0 or 1): rows whose fitted probability is 0 or 1 to R's precision, or a fit that did not converge. It happens when a predictor, or a mix of them, splits the yes and no rows perfectly; the coefficients involved then drift toward infinity, as R's warning "fitted probabilities numerically 0 or 1 occurred" says. The card names the rows and shows each row at its fitted log odds with the logistic curve.
- **Events per predictor** (rule of 10): rows of the rarer outcome for each coefficient beyond the intercept. Under about 10, coefficients tend to be biased away from 0 (Peduzzi and others, 1996); later work finds 5 to 9 often enough (Vittinghoff and McCulloch, 2007).
- **Predictors not tangled** (VIF): the variance inflation factor of each term, from the correlations of the coefficients, generalized for a term of several columns. Over 5 is worth a look.
- **Straight in the logit** (Box–Tidwell): x log(x) is added for each numeric predictor whose values are all above 0, and a likelihood-ratio test asks whether the fit improves. The card's picture is the standardized deviance residuals against the fitted log odds, with a smooth curve.
- **Cases that pull the fit** (Cook's D): each row's Cook's distance, carried over to logistic models by Pregibon (1981), against 4/n.

![The card for cases that pull the fit: Cook's distance for each row, the cut at 4/n, and what you could do](images/logit-check-card.png)

**Mild and serious.** A check that is worth a look is called **mild** or **serious**, in the Model checks line, on its chip and on its card. A mild flag is past its cut but not far enough to change what the model says: its card explains it and where it would turn serious, and offers no other way to fit the model. A flag is serious at a p-value under .001 for a test, a VIF of 10 or more, a Cook's D over 1, fewer than 5 events for each predictor, Pearson's chi-square over its degrees of freedom of 2 or more, or any rows the model predicts with certainty. Only a serious flag shows **You could** steps and a **Try** link. When nothing is flagged the line says "all 5 fine: no problem found".

The assumptions table gives, for each check, its result, why it was flagged or not, what a failure does to the estimates and to the p-values, and, for a serious check, a **Try** link. Independent rows come from how the data were collected and are not tested.

**You could** steps run base R as a command, shown in Results with the code they ran:

- **Firth logistic**: the model fitted again by Firth's penalized likelihood (Firth, 1993), which gives finite estimates under separation and less bias with few events. Its tests and intervals are Wald's; the `logistf` package gives profile penalized-likelihood intervals.
- **Show them in Data**: the rows at 0 or 1, or the cases over 4/n, as a data frame.
- **Try a curve**: a square of each numeric predictor added, with the likelihood-ratio test of the curve.
- **See how they correlate**: the correlations between the predictors.
- **Refit without them**: the coefficients and odds ratios with and without the cases over 4/n, side by side.

## Visualizations

Under the model checks a **Visualizations** shelf shows the figures and the table usually shown with a logistic model, each drawn from the model you fitted. It needs what Model checks needs, and the tiles of predicted chances also need everything in the model to be a number. Click a tile to open its card: the figure, then the reading: the answer in one bold line, two or three plain sentences with your numbers, **How to read it**, the technical numbers on one small gray line, and a **Let's ask Rocky** box, a made-up scene from *Rocky* (1976) with the same numbers. The readings are general explanations filled in with your model's numbers by fixed rules; no AI service writes them. Then come the R it adds to your Script (in a box about six lines high that scrolls down and across), and **Add to Results**, **Save as PNG**, **Save as PDF** and **Copy R code**. The R is base R, so it runs in plain R as it stands. Each likely range is where the true value sits, 95% sure. (For the technically minded: these are Wald intervals, as `confint.default()` gives, and a chance's range is worked out on the log-odds scale and then turned into a chance, as `predict(type = "link", se.fit = TRUE)` does.)

![A logistic model's Visualizations shelf](images/logit-shelf.png)

- **Odds ratios**: a dot for each thing in the model, with a line for its likely range. Each row gives its name with the step under it ("per 100 lb"), and at the right the change in words ("55% lower odds") with its likely range under it ("likely 19% to 76% lower"). The scale is balanced about "same" (no change), with its ticks in words ("¼ the odds", "half", "same", "double", "4 times"), so half and double sit the same distance from "same"; it reaches as far as the rows need. **Per** picks the step: **Round step** (the default), **Typical change**, **1 unit**, or **A step I choose**, typed for each. A typical change is how far values usually sit from their average (statisticians call it one standard deviation). A round step is the largest of 1, 10, 100 and so on (or 0.1, 0.01 and so on) that is no bigger than a typical change and keeps the change between a fifth and 5 times the odds, so the change is one you can picture: for weight in 1,000 lb that is 100 lb, not a typical change (about 1,000 lb), where the odds would fall to 1/2,700. Which one matters most is still judged by a typical change in each. The other choices draw exactly the step they name. Under the reading, **Where the numbers come from** shows each odds ratio worked out in plain steps: the number R gives (in log odds), times the step, exponentiated (e raised to that), the odds ratio and the change in words (for weight: −8.08 × 0.1 = −0.81, e^(−0.81) = 0.45, 55% lower odds).
- **Predicted chance**: the chance of the outcome along one predictor, with its 95% band, the other predictors held at their means. **Along** picks the predictor.
- **Chance at chosen levels**: the same curve drawn once for each level of a second predictor, as Stata's `margins` with `marginsplot` would show. **Lines at** picks which one, and the levels are **Low, average, high** (a typical change below and above the average), **Quarter points** (a quarter, half and three quarters of the way up the data: the quartiles), or values you type. Under the figure a table gives the chance at low, average and high values of the first one for each line, and a worked example shows one of its numbers worked out by hand: the log odds as the sum of the model's coefficients times the values, then the chance as 1 / (1 + e^(−log odds)).
- **APA table**: odds ratios, z, p and, in the last column, their 95% intervals, with a note giving N, McFadden's R² and the likelihood-ratio test. It has **Save as Word** and **Save as CSV**.
- **What would it predict?**: a slider for each predictor; the card shows the predicted chance and its 95% interval as you move them.

![Chance at chosen levels: the chance along one thing in the model at low, average and high levels of another](images/logit-levels.png)

![The odds-ratio card, per a round step: 100 lb of weight and 10 hp](images/logit-odds.png)

On hold: lines at each level of a factor, factor predictors in the tiles of predicted chances, and the Calibration and Misses by group figures (taken off the shelf at the owner's request, 2026-12-12).

## Compare models

Logistic models are pinned and compared as linear ones are (see **Reading a linear model**): press **Pin** on the **Logistic model** line of each model's summary, then **Compare models (2) ›**. The two kinds are never mixed: while linear models are pinned, **Pin** on a logistic model is grayed out, and the other way round. The card puts the models side by side and works out which fits better with the tests that suit a 0/1 outcome:

- **The table**: each term's estimate in log odds (e raised to it is the odds ratio) with R's stars and its standard error, then McFadden's R², the deviance, AIC, BIC and the rows used. The lowest AIC and BIC are in color; McFadden's R² and the deviance name no best, since adding a term always raises the one and lowers the other.
- **The likelihood-ratio test**: when each model is nested in the next and they use the same rows, the larger model's drop in deviance is a chi-square with as many degrees of freedom as the terms it adds, as `anova(m1, m2, test = "Chisq")` gives it. A small p says the added terms lower the misfit by more than chance would. It takes the place of the F test of linear models.
- **AIC and BIC**: lower is better, for any models fitted to the same rows and outcome, nested or not (Burnham and Anderson, 2002).

The same checks as for linear models apply: models with different outcomes are not compared, and models that used different rows can be fitted again on the rows they share.
