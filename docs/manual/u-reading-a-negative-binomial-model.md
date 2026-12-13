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

Under the summary a **Model checks** line sums the checks up, with chips and the **Assumptions** table, as for a Poisson model. They come with a model RCraft can see (the object named in `summary(fit)`, or a `MASS::glm.nb()` call of plain arguments), fitted without weights. A check reads a number against a usual cut and says so; it is a tool for you to read, not a verdict, and every card ends "Yours to judge".

- **Extra spread** (theta). The likelihood-ratio test above. It is worth a look when its p-value is 0.05 or more: the data show no clear extra spread, theta is then poorly pinned down, and a Poisson model may do as well. The step **Poisson beside it** fits the Poisson model with the standard errors of both side by side and the test.
- **Spread of the counts**. **Pearson's chi-square over the residual degrees of freedom**, read against the negative binomial's own variance. It is about 1 when the model fits the spread; worth a look over 1.5. There is no test here, only the cut. The picture puts the rows in up to 8 groups by expected count: each dot is a group's average expected count against its average squared miss, with a dashed curve where the variance is the mean plus its square over theta.
- **Fit of the counts**. The residual deviance, with theta held at its estimate, tested as a chi-square on the residual degrees of freedom; worth a look when its p is under 0.05. The picture is each row's standardized Pearson residual against the fitted log count.
- **Zeros**. The rows with a count of 0 against the zeros the model expects, the sum over the rows of the negative binomial chance of 0 at each row's expected count and theta. The gap is tested, either way, as the squared gap over the variance of the number of zeros (the sum of the chance of a zero times the chance of not), on 1 degree of freedom. It is a rough test: it does not allow for the model's numbers having been estimated. Worth a look when there are more zeros than expected and p is under 0.05; a zero-inflated or hurdle model (the pscl package, which RCraft installs only on your yes) separates the zeros.
- **Cases that pull the fit** (Cook's D), over 4 divided by the number of rows, and the **Offset**, named and not judged.

A chip that is worth a look offers **You could** steps, each run as a command with its R shown in Results, in base R: **Poisson beside it**, **Try a curve** (a square of each numeric predictor with the likelihood-ratio test of the curve), **Robust errors** (sandwich standard errors of the HC3 form with theta held at its estimate), **Refit without them**, **Show them in Data** and **Counts seen and expected**.

Sources: Hilbe (2011, 2014), Venables and Ripley (2002), Cameron and Trivedi (2013), Agresti (2013), Cook (1977), Pregibon (1981), and the ASA statement on p-values (Wasserstein and Lazar, 2016).

## On hold

The Visualizations shelf for a negative binomial model, and Compare models, are on hold.
