# Reading a zero-inflated model

After a zero-inflated model, Results shows its summary as **two tables with links**, as it does for a [Poisson model](u-reading-a-poisson-model), a [negative binomial model](u-reading-a-negative-binomial-model), a [logistic model](u-reading-a-logistic-model) and a [linear model](u-reading-a-model). The first, the **count part**, says how many; the second, the **zero part**, says which cases can only show 0. Click a number, a name or the stars, and a card explains it in plain words with this model's numbers filled in. The cards do not judge the model for you: what the numbers mean for your question is yours to decide.

The links come with the summary of a model fitted by `pscl::zeroinfl` with the log link for the counts (Poisson or negative binomial) and the logit link for the zero part (the usual ones), typed as `summary(fit)`. The pscl package is not part of R; RCraft installs it only on your yes, and the model is already fitted by the time these tables show. Models with another link for the zero part, and hurdle models (`pscl::hurdle`), show R's tables without the links.

## Two parts

Some zeros in count data are just counts of 0: a person who could have had a claim and had none. Others are cases that **could not** have had one at all: a person who never drives. A zero-inflated model keeps the two apart:

- The **count part** is a Poisson or negative binomial model of the counts among the cases that can show them. Its coefficients are read as **rate ratios**, as in a [Poisson model](u-reading-a-poisson-model): each extra unit of a predictor multiplies the expected count by the ratio.
- The **zero part** is a logistic model of whether a case is one of the always-zero cases. Its coefficients are read as **odds ratios**: each extra unit multiplies the odds of being an always-zero case by the ratio.

A 0 in the data can come from either part, so the two parts are fitted together and neither table is read alone. A predictor may be in one part, the other or both. In `y ~ x | z`, `x` is in the count part and `z` in the zero part.

The count part's table has a row **Log(theta)** for a negative binomial model: R's own number, shown as printed, without a card. Theta has its own tile.

## Tiles under the count table

- **AIC**: for choosing between models of the same counts and rows; the two parts' numbers are all counted.
- **Extra zeros**: the average chance, over the rows, that the zero part gives that a case can only show 0, and its smallest and largest. It is not the share of zeros in the data: the count part gives zeros too.
- **Dispersion** (zero-inflated Poisson): Pearson's chi-square over the residual degrees of freedom.
- **Theta** (zero-inflated negative binomial): how far the counts spread beyond Poisson, its standard error and the likelihood-ratio test against the zero-inflated Poisson model of the same parts, its p halved because the Poisson model sits on the edge of the negative binomial one.
- **Rows used**.

## Model checks

Under the count table a **Model checks** line works as it does for a [Poisson model](u-reading-a-poisson-model): each chip opens a card with its numbers, what it means here and, when it is worth a look, steps you could take, each run in R with its code shown. A weighted model gets no checks.

- **Zero part** (Vuong): the zero-inflated model against the same counts fitted without a zero part (a Poisson or negative binomial model of the count formula), by Vuong's test for models that are not nested, in the AIC-corrected form `pscl::vuong()` prints. A statistic below 0 favors the zero-inflated model; a p of 0.05 or more is worth a look: the zero part may not be adding anything. The step **Without a zero part** prints the two models' count coefficients and AICs side by side with Vuong's table.
- **Extra spread** (zero-inflated negative binomial): the likelihood-ratio test of theta against the zero-inflated Poisson model of the same parts, its p halved. Worth a look when it is 0.05 or more.
- **Spread of the counts**: Pearson's chi-square over its degrees of freedom, read against 1.5. No test of it is given: a ratio well over 1.5 means the counts vary more than the model expects.
- **Zeros**: the zeros seen against the zeros the whole model expects (the always-zero cases plus the zeros of the counts, summed over the rows), with a rough test of the gap that treats each row's chance as known. Worth a look when p is under 0.05, in either direction. The step **Counts seen and expected** prints each count from 0 to 10 with the rows that have it and the rows the model expects.
- **Offset**: named, not judged. See below.

There is no check of cases that pull the fit: Cook's distance is not defined for this model. Nor is there a check of the zero part's own form.

## Exposure and offsets

With an offset in the count part, `y ~ x + offset(log(days)) | z`, the model describes **rates**: every card says "rate" in place of "count", and a rate ratio compares rates for the same exposure. The offset is in the count part only; the zero part does not use it, and an offset written after the bar is not read.

## What the numbers are and are not

A zero-inflated model has more numbers than the model without a zero part, and more ways to fit the same data. The Vuong check is a tool for asking whether the extra part earns its place; it does not say the model is true. Read the zero part's coefficients with care when a predictor is in both parts, as the two parts then compete for the same pattern in the data.

Sources: Lambert (1992), Zeileis, Kleiber and Jackman (2008), Vuong (1989), Cameron and Trivedi (2013), Hilbe (2011, 2014), Agresti (2013), and the ASA statement on p-values (Wasserstein and Lazar, 2016).

## Visualizations

Under the model checks of the **count part's table** a **Visualizations** shelf shows the same five tiles as for a Poisson model: **Rate ratios**, **Expected count** along a predictor, **Count at chosen levels**, the **Table for a paper** and **What would it predict?**. The zero part's table has none; its figures are on the count part's. The shelf needs what Model checks needs (a zero-inflated model RCraft can see, fitted without weights). The tiles of expected counts also need every predictor to be a plain number, and the zero part to have an intercept and only predictors the count part has too, so that one setting of the sliders fills both parts; a tile that cannot be drawn says why under the shelf. Click a tile to open its card: the figure, what it shows for your model, then **How to read it**, the R it adds to your Script, and **Add to Results**, **Save as PNG**, **Save as PDF** and **Copy R code**. The R is base R, so it runs in plain R as it stands.

What differs from a Poisson model:

- **Expected count** is the count part's mean times the chance of not being an always-zero case, so it counts the cases that can only show 0. It is worked on the log scale from both parts' coefficients and their joint covariance (the delta method), and the band is the 95% interval of that average. It need not bend the way a plain count model's line does, because both parts move with the predictors.
- **Rate ratios** are the count part's: they compare cases that can have counts. What moves the chance of an always-zero case is in the zero part's odds ratios, in the **Table for a paper**.
- **Table for a paper** has a block for each part, rate ratios for the count part and odds ratios for the zero part, with z, p and the 95% interval; a negative binomial model's note also gives theta.
- **What would it predict?** The range 95% of single cases would fall in comes from a mix: with the chance of an always-zero case, a case is 0; otherwise it comes from the count part's Poisson (`qpois()`) or negative binomial (`qnbinom()` with theta) distribution. The range often starts at 0.
- With an offset or an exposure every card and picture speaks of an **expected rate per unit of exposure**, as for a Poisson model. A zero part with its own offset has no shelf.

Sources: Lambert (1992), Zeileis, Kleiber and Jackman (2008), Cameron and Trivedi (2013), Hilbe (2011, 2014), Gelman and Hill (2007), APA (2020).

## Compare models

Zero-inflated models are pinned and compared as Poisson ones are (see **Reading a Poisson model**): press **Pin** on the **Zero-inflated model, count part** line of each model's summary, then **Compare models (2) ›**. The kinds are never mixed: Poisson, negative binomial, linear, logistic and zero-inflated models are not compared with each other, and neither is a zero-inflated Poisson model with a zero-inflated negative binomial one. The card puts the models side by side:

- **The table**: each term of both parts in one list, the count part's as `count: x` in log expected counts (with an offset, log rates) and the zero part's as `zero: x` in log odds of an always-zero case, each with R's stars and its standard error (a negative binomial model's `Log(theta)` last); then the log likelihood, Pearson's chi-square over its degrees of freedom, AIC, BIC and the rows used. The lowest AIC and BIC are in color; the log likelihood and the Pearson ratio name no best, since adding a term always raises the first.
- **The likelihood-ratio test**: when each model is nested in the next (the columns of each part lie inside the larger model's, with the same counts, rows and offset), twice the rise in log likelihood is a chi-square with as many degrees of freedom as the parameters added to either part. A small p says the added terms raise the fit by more than chance would.
- **AIC and BIC**: lower is better, for any models fitted to the same rows and outcome, nested or not (Burnham and Anderson, 2002).
- **When the counts vary more than the model expects** (Pearson's chi-square over df above 1.5 for any model) the card says so; look at each model's Model checks first.

Whether the zero part earns its place is a different question, which the Vuong check in Model checks asks of one model. The same checks as for linear models apply: models with different outcomes are not compared, and models that used different rows can be fitted again on the rows they share.

Sources: Burnham and Anderson (2002), Akaike (1974), Schwarz (1978), Zeileis, Kleiber and Jackman (2008), Cameron and Trivedi (2013), Hilbe (2011, 2014).

## On hold

Hurdle models and a zero-inflated model with another link for the zero part are on hold.
