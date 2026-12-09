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

A card has the same parts as a linear model's: the numbers with what each one says, notes after a dot, **Read more** (this page), **Elsewhere** (a page of UCLA's statistics consulting site, opened in your browser only when you click it; see [What RCraft sends](u-privacy)), and **Sources** with **Copy citations**. An exact p is a plain decimal, "p-value: 0.04091", or "p-value: < .00001" below that.

## Coefficients and odds ratios

A logistic model predicts the log odds that the outcome is "yes": for a 0/1 outcome, that it is 1; for a factor, that it is its second level; for text, the second in alphabetical order. A coefficient is the change in those log odds that goes with one unit more of the predictor, with the other predictors held fixed.

- **Odds ratio**: the coefficient raised to e. The odds are multiplied by it for each unit more of the predictor: 1.04 means 4% higher odds, 0.5 halves them, 1 is no change.
- **Odds, not probabilities**: doubling the odds does not double the probability. How far the probability moves depends on where it starts.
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

**McFadden's R²** is 1 minus the residual deviance over the null deviance. It is not a share of variance explained and runs much lower than a linear model's R²; McFadden described 0.2 to 0.4 as an excellent fit. Other pseudo R²s (Cox and Snell, Nagelkerke, Tjur) give other numbers for the same model. It is given when RCraft can see the model's outcome as rows of 0 and 1: the model named in `summary(fit)`, or a `glm()` call of plain names that can be run again.

## The likelihood-ratio test

The drop from the null deviance to the residual deviance, tested as a chi-square on as many degrees of freedom as there are coefficients beyond the intercept. It asks whether the predictors together fit better than the intercept alone, as the F test does for a linear model. It is usually reported as χ²(2, N = 32) = 33.17, p < .001.

## Rows used

How many rows the model was fitted to, and how many were left out for a missing value. When RCraft can see the outcome, the card also gives how many rows are "yes", and how many rows of the rarer outcome there are for each coefficient: a common rule of thumb asks for about 10 (Peduzzi and others, 1996), and later work finds it can often be relaxed (Vittinghoff and McCulloch, 2007).

## Coming next

Model checks suited to a logistic model and a Visualizations shelf (an odds-ratio plot, predicted probabilities, a "What would it predict?" slider) are the next steps. Compare models works on linear models for now.
