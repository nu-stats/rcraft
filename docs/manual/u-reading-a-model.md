# Reading a linear model

After a linear model, Results shows R's summary with links. Each term's name and its numbers, the significance stars and the fit measures under the table are links: click one and a card says what it is and reads the number for this model in plain words. R's own printed text is still in the log and the script, and **Copy** and **Save as CSV** take R's own cells.

The links come with the summary of a model fitted by `lm()`, from **Statistics > Linear models > Linear model** or typed as `summary(fit)`. The cards are worked out on this computer from fixed rules and R's numbers; nothing is sent anywhere.

![A linear model's summary in Results: the terms, numbers, stars and fit measures are links](images/model-table.png)

## The table

- **Term**: the predictor's variable label when it has one (set with **Data > Variable label**), with R's name beside it; **Intercept** for the intercept.
- **Estimate**, **Std. Error** and **t value** as R printed them, cut to the decimals chosen in [Preferences](u-preferences).
- **95% interval**: where the estimate is likely to be, as `confint()` gives it.
- **Stars**: R's significance stars. Click one for the exact p.

A term whose 95% interval reaches zero is drawn faded: a null finding at the 5% level. R², adjusted R², the residual standard error and the F test sit under the table as tiles.

## A card

![The card for weight: each of its numbers read for this model](images/model-card.png)

Each card has the same parts:

- the number or numbers, each with what it says for this model;
- **Why it matters here** and **Watch out**, for a fit measure, or how a null finding is usually reported;
- **Read more**: this page;
- **Elsewhere**: a page of UCLA's statistics consulting site, opened in your browser only when you click it (see [What RCraft sends](u-privacy));
- **Sources**, and **Copy citations**, which puts them on the clipboard. **Esc** closes the card.

An exact p is written as a plain decimal, for example "p-value: 0.00036", never in scientific notation; below 0.00001 it is written "p-value: < .00001".

## Coefficients

A slope is the change in the outcome that goes with one unit more of the predictor, on average, with the other predictors held fixed. The card also gives:

- **Standardized β**: the slope when both are measured in standard deviations, so predictors in different units can be compared. It is given for numeric predictors of a model with an intercept and no weights.
- **Std. error**: how far the estimate would move from sample to sample, and the 95% interval.
- **t value**: how many standard errors the estimate is from zero.
- **p-value**: how often an estimate this far from zero would turn up if there were no link. It is not the chance the finding is wrong, nor how big the effect is.

A model of observational data shows an association, not proof of cause.

## The intercept

The intercept is the outcome the line gives when every predictor is 0 (and each factor is at its first level). When 0 lies outside the data, it is not read on its own: it sets where the line sits. Centring the predictors (taking their means away) gives an intercept for the average row.

## Results that are not significant

A p above 0.05, with an interval that includes zero, means the data fit no link once the other predictors are held fixed. That is not proof of no link: with few rows a small one may be too small to see. It is usually reported as a null finding, with its size and interval, for example b = 1.62, 95% CI [−0.90, 4.13], t(28) = 1.32, p = .199, without reading the size.

## Measures of fit

- **R²**: the share of the differences in the outcome that the model accounts for. It never falls when a predictor is added, so it is not for comparing models.
- **Adjusted R²**: R² with a charge for each predictor; for comparing models with different numbers of predictors on the same rows.
- **Residual standard error**: the typical distance between a row's outcome and the line, in the outcome's units.

A high R² does not mean the model is right or causal; look at the residuals too (**Objects > Model > Diagnostic plots**).

## The F test

The F test asks whether all the slopes are zero together. A small p says the predictors together tell you something about the outcome, but not which one. It is almost always small with real predictors, so it is rarely the finding a paper reports. To test one model against a larger one, use **Objects > Model > Compare models**.
