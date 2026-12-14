# Reading a negative binomial model

After a negative binomial model, Results shows its summary with links, as it does for a [Poisson model](u-reading-a-poisson-model), a [logistic model](u-reading-a-logistic-model) and a [linear model](u-reading-a-model). A **Negative binomial model** line names the outcome (a count), the data and how many rows were used. Under it each term's name, the significance stars, the numbers and the fit measures are links: click one and a card opens just above it. **R's printout** opens R's own table and text; **Copy table** takes R's own cells.

The links come with the summary of a model fitted by `MASS::glm.nb` with the log link (the usual one), from **Statistics > Generalized models > Negative binomial model**, or typed as `summary(fit)`. MASS is a recommended package that comes with R. Fits with another link, and quasi-Poisson fits, show R's table without the links. The cards are worked out on this computer from fixed rules and R's numbers; nothing is sent anywhere.

A card is a general explanation of the number you clicked, with this model's numbers filled in. It does not judge the model for you: what the numbers mean for your question is yours to decide.

## What differs from a Poisson model

A Poisson model expects the variance of a count to equal its mean. A negative binomial model lets the variance grow faster: **a row's variance is its expected count plus the square of that over theta**. Theta is estimated from the data along with the coefficients. A small theta means a lot of extra spread; a very large theta is a Poisson model. Everything else reads as it does for a Poisson model: the coefficients are log rates, a **rate ratio** is a coefficient raised to e, and a rate ratio multiplies the expected count, it does not add to it. See [Reading a Poisson model](u-reading-a-poisson-model) for the table, the cards, exposure and offsets, deviance, AIC and the likelihood-ratio test.

With an **offset** (the log of an exposure, in the formula as `offset(log(years))`), the model describes **rates**: the count for each unit of exposure. Every card then speaks of an expected rate, and a rate ratio compares rates with the exposure held the same.

## Theta

The **Theta** tile gives theta and its standard error. The card also gives the **likelihood-ratio test of the extra spread against a Poisson model** of the same formula: twice the gap between the two log likelihoods, on 1 degree of freedom. Its p-value is **halved**, because the Poisson model sits on the edge of the negative binomial one (theta at infinity), as `MASS` and the literature report it (Hilbe, 2011). It is usually reported as θ = 2.00 (SE 0.48); LR χ²(1) = 52.25 against Poisson, p < .001.

The standard errors of the coefficients take theta as known, though it was estimated from the same data, so they are a little narrower than they would be if its own uncertainty were counted. The deviance and the likelihood-ratio test of the predictors are worked out with theta held at its estimate; the AIC counts theta as a number estimated.

## Model checks

Under the summary a **Model checks** line sums the checks up, with chips and the **Assumptions** table, as for a Poisson model. They come with a model RCraft can see (the object named in `summary(fit)`, or a `MASS::glm.nb()` call of plain arguments), fitted without weights. A check reads a number against a usual cut and says so; it is a tool for you to read, not a verdict, and every card ends "Yours to judge". Flags are mild or serious as for a Poisson model, and only a serious one offers **You could** steps.

- **Extra spread** (theta). The likelihood-ratio test above. It is worth a look when its p-value is 0.05 or more: the data show no clear extra spread, theta is then poorly pinned down, and a Poisson model may do as well. The step **Poisson beside it** fits the Poisson model with the standard errors of both side by side and the test.
- **Spread of the counts**. **Pearson's chi-square over the residual degrees of freedom**, read against the negative binomial's own variance. It is about 1 when the model fits the spread; worth a look over 1.5. There is no test here, only the cut. The picture puts the rows in up to 8 groups by expected count: each dot is a group's average expected count against its average squared miss, with a dashed curve where the variance is the mean plus its square over theta.
- **Fit of the counts**. The residual deviance, with theta held at its estimate, tested as a chi-square on the residual degrees of freedom; worth a look when its p is under 0.05. The picture is each row's standardized Pearson residual against the fitted log count.
- **Zeros**. The rows with a count of 0 against the zeros the model expects, the sum over the rows of the negative binomial chance of 0 at each row's expected count and theta. The gap is tested, either way, as the squared gap over the variance of the number of zeros (the sum of the chance of a zero times the chance of not), on 1 degree of freedom. It is a rough test: it does not allow for the model's numbers having been estimated. Worth a look when there are more zeros than expected and p is under 0.05; a zero-inflated or hurdle model (the pscl package, which RCraft installs only on your yes) separates the zeros.
- **Cases that pull the fit** (Cook's D), over 4 divided by the number of rows, and the **Offset**, named and not judged.

A chip that is serious offers **You could** steps, each run as a command with its R shown in Results, in base R: **Poisson beside it**, **Try a curve** (a square of each numeric predictor with the likelihood-ratio test of the curve), **Robust errors** (sandwich standard errors of the HC3 form with theta held at its estimate), **Refit without them**, **Show them in Data** and **Counts seen and expected**.

Sources: Hilbe (2011, 2014), Venables and Ripley (2002), Cameron and Trivedi (2013), Agresti (2013), Cook (1977), Pregibon (1981), and the ASA statement on p-values (Wasserstein and Lazar, 2016).

## Visualizations

Under the model checks a **Visualizations** shelf shows the same five tiles as for a Poisson model, drawn from the negative binomial model you fitted: **Rate ratios**, **Expected count** along a predictor, **Count at chosen levels**, the **Table for a paper** and **What would it predict?**. It needs what Model checks needs (a negative binomial model RCraft can see, fitted without weights), and the tiles of expected counts also need every predictor to be a plain number; a tile that cannot be drawn says why under the shelf. Click a tile to open its card: the figure, what it shows for your model, then **How to read it**, the R it adds to your Script, and **Add to Results**, **Save as PNG**, **Save as PDF** and **Copy R code**. The R is base R, so it runs in plain R as it stands (the model's own `coef()` and `vcov()`, with theta held at its estimate). Intervals are 95% Wald intervals worked on the log scale and exponentiated, the same as for a Poisson model.

What differs from a Poisson model:

- **What would it predict?** The range 95% of single cases would fall in comes from a negative binomial distribution with the model's theta (`qnbinom()` at 0.025 and 0.975, with `size = theta` and `mu` the expected count). It is wider than a Poisson range at the same mean, because the counts spread more: the variance is the mean plus the mean squared over theta.
- **Table for a paper:** the note also gives theta and its standard error, as `summary()` prints them.
- The rest (rate ratios, the expected count and its band, the lines at chosen levels) are as for a Poisson model, and so is the rule for an offset: with an offset or an exposure every card and picture speaks of an **expected rate per unit of exposure**, the dots are each row's count divided by its own exposure, and the table's note says the rate ratios compare rates.

Sources: Hilbe (2011, 2014), Cameron and Trivedi (2013), Gelman and Hill (2007), Gelman, Pasarica and Dodhia (2002), Kastellec and Leoni (2007), APA (2020).

## Compare models

Negative binomial models are pinned and compared as Poisson ones are (see **Reading a Poisson model**): press **Pin** on the **Negative binomial model** line of each model's summary, then **Compare models (2) ›**. The kinds are never mixed: Poisson, negative binomial, zero-inflated, linear and logistic models are not compared with each other. The card puts the models side by side:

- **The table**: each term's estimate (a log expected count, or a log rate with an offset) with R's stars and its standard error, then the log likelihood, Pearson's chi-square over its degrees of freedom, AIC, BIC and the rows used. The lowest AIC and BIC are in color. The deviance is not shown: each model has its own theta, so deviances do not compare. The log likelihood and the Pearson ratio name no best, since adding a term always raises the first.
- **The likelihood-ratio test**: when each model is nested in the next (the columns of one lie inside the larger model's, with the same rows and offset), twice the rise in log likelihood is a chi-square with as many degrees of freedom as the terms added. Each model keeps its own theta, as `anova()` in `MASS` does. A small p says the added terms raise the fit by more than chance would.
- **AIC and BIC**: lower is better, for any models fitted to the same rows and outcome, nested or not (Burnham and Anderson, 2002).
- **When the counts vary more than the model expects** (Pearson's chi-square over df above 1.5 for any model) the card says so; look at each model's Model checks first.

## On hold

A hanging-rootogram picture of the counts, lines at each level of a factor, and factor predictors in the tiles of expected counts are on hold.
