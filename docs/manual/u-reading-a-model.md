# Reading a linear model

After a linear model, Results shows its summary with links. A **Linear model** line names the outcome, the data and how many rows were used. Under it each term's name, the significance stars and the fit measures are links, and so are the numbers: click one and a card opens just above it, saying what it is and reading the number for this model in plain words. **R's printout** opens R's own table and text, with **Save as CSV**; **Copy table** takes R's own cells.

The links come with the summary of a model fitted by `lm()`, from **Statistics > Linear models > Linear model** or typed as `summary(fit)`. The cards are worked out on this computer from fixed rules and R's numbers; nothing is sent anywhere.

![A linear model's summary in Results: the terms, numbers, stars and fit measures are links](images/model-table.png)

## The table

- **The term**: the predictor's variable label when it has one (set with **Data > Variable label**), with R's name beside it; **(Intercept)** for the intercept.
- **Estimate**, **Std. error** and **t** as R printed them, cut to the decimals chosen in [Preferences](u-preferences). R's significance stars follow the standard error: click them for the exact p.
- **95% interval**: where the estimate is likely to be, as `confint()` gives it.

A term whose 95% interval reaches zero is drawn faded: a null finding at the 5% level. R², adjusted R², the residual standard error and the F test sit under the table as tiles.

## A card

![The card for weight: each of its numbers read for this model](images/model-card.png)

Each card has the same parts:

- its title, and beside it R's name and the model;
- the numbers, each with what it says for this model;
- a note after a dot: orange for a watch-out, green when all is well, grey for how a result is usually reported;
- **Read more**: this page;
- **Elsewhere**: a page of UCLA's statistics consulting site, opened in your browser only when you click it (see [What RCraft sends](u-privacy));
- **Sources**, and **Copy citations**, which puts them on the clipboard.

The card sits just above what you clicked, which keeps an orange ring round it. **Esc**, or a click outside the card, closes it.

An exact p is written as a plain decimal, for example "p-value: 0.00036", never in scientific notation; below 0.00001 it is written "p-value: < .00001".

## Coefficients

A slope is the change in the outcome that goes with one unit more of the predictor, on average, with the other predictors held fixed. The card also gives:

- **Standardized β**: the slope when both are measured in standard deviations, so predictors in different units can be compared. It is given for numeric predictors of a model with an intercept and no weights.
- **Std. error**: how far the estimate would move from sample to sample, and the 95% interval.
- **t value**: how many standard errors the estimate is from zero.
- **p-value**: how often an estimate this far from zero would turn up if there were no link. It is not the chance the finding is wrong, nor how big the effect is.

A model of observational data shows an association, not proof of cause.

## Stars and p-values

R's stars only sort p into bins: `***` below 0.001, `**` below 0.01, `*` below 0.05 and `.` below 0.1. Click a term's stars for a card with the exact p of every term in the model. A paper reports the exact p (APA style: to two or three decimals, and p < .001 below that) rather than the stars.

## The intercept

The intercept is the outcome the line gives when every predictor is 0 (and each factor is at its first level). When 0 lies outside the data, it is not read on its own: it sets where the line sits. Centring the predictors (taking their means away) makes it the outcome of an average row; the card gives that number.

## Results that are not significant

A p above 0.05, with an interval that includes zero, means the data fit no link once the other predictors are held fixed. That is not proof of no link: with few rows a small one may be too small to see. It is usually reported as a null finding, with its size and interval, for example b = 1.62, 95% CI [−0.90, 4.13], t(28) = 1.32, p = .199, without reading the size.

## Measures of fit

- **R²**: the share of the differences in the outcome that the model accounts for. It never falls when a predictor is added, so it is not for comparing models.
- **Adjusted R²**: R² with a charge for each predictor; for comparing models with different numbers of predictors on the same rows.
- **Residual standard error**: the typical distance between a row's outcome and the line, in the outcome's units. Its card gives the row the model misses most, the middle half of the misses, and reads the typical miss next to the outcome's range.

A high R² does not mean the model is right or causal; look at the residuals too (**Objects > Model > Diagnostic plots**).

## The F test

The F test asks whether all the slopes are zero together. A small p says the predictors together tell you something about the outcome, but not which one. It is almost always small with real predictors, so it is rarely the finding a paper reports. To test one model against a larger one, use **Objects > Model > Compare models**.
