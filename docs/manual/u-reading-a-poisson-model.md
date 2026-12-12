# Reading a Poisson model

After a Poisson model, Results shows its summary with links, as it does for a [linear model](u-reading-a-model) and a [logistic model](u-reading-a-logistic-model). A **Poisson model** line names the outcome (a count), the data and how many rows were used. Under it each term's name, the significance stars, the numbers and the fit measures are links: click one and a card opens just above it. **R's printout** opens R's own table and text; **Copy table** takes R's own cells.

The links come with the summary of a model fitted by `glm(..., family = poisson)` with the log link (the usual one), from **Statistics > Generalized models > Poisson model** with the Poisson family, or typed as `summary(fit)`. Quasi-Poisson and negative binomial fits, and Poisson fits with another link, show R's table without the links. The cards are worked out on this computer from fixed rules and R's numbers; nothing is sent anywhere.

A card is a general explanation of the number you clicked, with this model's numbers filled in. It does not judge the model for you: what the numbers mean for your question is yours to decide.

![A Poisson model's summary in Results: the terms, numbers, stars and fit measures are links](images/poisson-table.png)

## The table

- **The term**: the predictor's variable label when it has one, with R's name beside it; **(Intercept)** for the intercept.
- **Log rate** (the estimate), **SE** (its standard error) and **z** as R printed them, cut to the decimals chosen in [Preferences](u-preferences). R's significance stars follow the standard error: click them for the exact p.
- **Rate ratio**: the estimate raised to e. The intercept has none: raised to e it is an expected count, not a ratio, and its card reads it.
- **95% CI**: the 95% interval of the rate ratio. It is the Wald interval, the estimate ± 1.96 standard errors raised to e, which agrees with z and p. R's `confint()`, which the Poisson model dialog prints under the summary, gives profile-likelihood intervals instead; they can differ a little, more so with few rows.

A term whose interval includes 1 (no change in the expected count) is drawn faded: a null finding at the 5% level. The deviance, AIC, the likelihood-ratio test, the dispersion and the rows used sit under the table as tiles.

## A card

![The card for a term: its rate ratio, with this model's numbers filled in](images/poisson-card.png)

A card has the same parts as a logistic model's: the answer in one bold line ("More horsepower, a higher expected count of carburetors."), a few numbers with one plain sentence each, the raw numbers (log rate, SE, z) in one gray line, notes after a dot, **Read more** (this page), **Elsewhere** (a page of UCLA's statistics consulting site, opened in your browser only when you click it; see [What RCraft sends](u-privacy)), and **Sources** with **Copy citations**. An exact p is a plain decimal, "p-value: 0.00085", or "p-value: < .00001" below that.

## Coefficients and rate ratios

A Poisson model predicts the logarithm of the expected count of the outcome. A coefficient is the change in that log with one unit more of the predictor, the other predictors held fixed.

- **Rate ratio**: the coefficient raised to e. The expected count is **multiplied** by it for each unit more of the predictor: 1.5 means 50% higher, 0.5 halves it, 1 is no change. Two units multiply it twice (the ratio squared), because each unit applies to the result of the one before.
- **Multiplies, not adds**: a rate ratio does not add a fixed number of counts. The change in the count is bigger where the expected count is bigger.
- **Per unit**: a coefficient is per one unit of its predictor. When the rate ratio per unit is very close to 1 (such as 1.006 per horsepower), the card reminds you that a larger amount (per 10, 100 or 1,000) can make it more intuitive; when it is very far from 1, a smaller amount. A rate ratio within a tenth of 1 is shown with three decimals.
- **A group against the first**: for a factor, a level's rate ratio compares its expected count with the first level's.
- **SE**, **z value** and **p-value**: as in a logistic model, with z in place of t. They take the Poisson model's spread as given (see Dispersion below).

A model of observational data shows an association, not proof of cause.

## Stars and p-values

R's stars sort p into bins: `***` below 0.001, `**` below 0.01, `*` below 0.05 and `.` below 0.1. Click a term's stars for the exact p of every term. A paper reports the exact p, and usually the rate ratio with its interval: RR = 1.006, 95% CI [1.002, 1.009], z = 3.34, p < .001.

## The intercept

The intercept is the log of the expected count when every predictor is 0. Raised to e it is that expected count. When 0 lies outside the data it only places the model. Centering the predictors makes it the log expected count for a row at their means; the card gives that number.

## Results that are not significant

A p above 0.05, with a rate ratio interval that includes 1, means these rows do not show a link once the other predictors are held fixed. That is not proof of no link. It is usually reported as a null finding, with its rate ratio and interval, without reading the size.

## Exposure and offsets

When a model counts events over different amounts of time, area or people, the usual way is an **offset**: the log of the exposure, added to the model with no coefficient of its own. The Poisson model dialog's **Exposure** box writes it as `offset = log(exposure)`; `offset(log(exposure))` in the formula does the same. The model then describes a **rate**, the count for each unit of exposure, and a rate ratio compares rates with the exposure held the same.

When a model has an offset, the **Poisson model** line names it, the cards say "expected rate" in place of "expected count", and the intercept's card gives the rate for one unit of exposure when the offset is the log of a named variable.

## Deviance and AIC

- **Deviance**: how far the model's expected counts are from the counts, summed over the rows: twice the log likelihood's gap to a model that matches every count. It has no scale of its own; it is read against its **degrees of freedom** (the rows less the numbers estimated), against the **null deviance** (the intercept alone), or between models fitted to the same rows.
- **AIC**: −2 times the log likelihood plus 2 for each number estimated. Lower is better, only between models of the same outcome on the same rows; a difference under about 2 is usually read as small.

## The likelihood-ratio test

The drop from the null deviance to the residual deviance, tested as a chi-square on as many degrees of freedom as there are coefficients beyond the intercept. It asks whether the predictors together fit the counts better than the intercept alone. It is usually reported as χ²(2, N = 32) = 14.77, p < .001. Like the SEs, it takes the Poisson spread as given.

## Dispersion

A Poisson model expects the counts to vary about as much as their expected values: the variance of a count equals its mean. The **Dispersion** tile gives one number for how the counts vary against that: **Pearson's chi-square over the residual degrees of freedom**. It is about 1 when the counts vary as the model expects, above 1 when they vary more, below 1 when they vary less. The card also gives the **residual deviance over the degrees of freedom**, a second reading of the same thing that is rougher when the expected counts are small (Cameron and Trivedi, 2013).

It is a number to read, not a test result, and the card says so: how far from 1 matters depends on your question, the size of the counts and how many rows there are. The SEs and intervals of a Poisson model take the spread as given; a quasi-Poisson model multiplies each SE by the square root of Pearson's chi-square over the degrees of freedom, a number the card works out. The Poisson model dialog's **Family** list fits a quasi-Poisson model, and **Statistics > Generalized models** has a negative binomial model.

Pearson's chi-square, and the zeros below, come when RCraft can see the fitted model: the object named in `summary(fit)`, or a `glm()` call of plain arguments (names, constants, a formula, `poisson()` and `offset = log(name)`). Without them the tile is the deviance over the degrees of freedom.

## Zeros and the spread of the counts

Two things worth looking at in the counts themselves, whatever the model:

- **Zeros**: the **Rows used** and **Dispersion** cards give how many rows have a count of 0, and how many zeros the fitted model expects (the sum, over the rows, of the Poisson chance of 0 at that row's expected count). More or fewer zeros than the model expects is something to look at.
- **Large counts**: the largest count, and how far apart the small and the large counts are.

## Rows used

How many rows the model was fitted to, and how many were left out for a missing value, with the counts' zeros, average and largest.

## On hold

Model checks, the Visualizations shelf and Compare models for a Poisson model are on hold; the **Poisson model** line has none of them yet.
