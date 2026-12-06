# A first session

This chapter walks through one short piece of work from start to end, using `mtcars`, a small data frame that comes with R: 32 cars from 1974, with their fuel use (`mpg`, miles per gallon), weight (`wt`, in thousands of pounds), horsepower (`hp`) and more. Each step names the menu entry, says what to choose and says what you should see. It takes about fifteen minutes.

## 1. Load the data

1. Choose **File > Example data**.
2. **Data** already says **mtcars**. Press **Run**.

The [Variables tab](data-and-properties) now lists the eleven columns of `mtcars`, and the status line says `mtcars: 32 observations × 11 variables`. Results shows the line of R that loaded it.

## 2. Look at it

1. Choose **Data** beside Results. The grid shows the 32 rows; scroll it, and hold the mouse over a column's name for its type.
2. Click `mpg` in the Variables tab. [Selected variable](data-and-properties), under it, now describes `mpg`: 32 observations, none missing, min 10.4, max 33.9.
3. Choose **Results** again to go back.

Looking costs nothing in R: the grid and Current data work from the table RCraft already has.

## 3. Summarise it

1. Choose **Statistics > Descriptives > Summary statistics**.
2. Under **Variables**, pick `mpg`, `wt` and `hp`.
3. Read the box headed **R that will run**. This is the exact code RCraft will send to R.
4. Press **Run**.

Results shows a table with the count, missing values, mean, standard deviation, minimum, quartiles and maximum of each variable. A table in Results has **Copy** and **Save as CSV** buttons above it.

## 4. Draw it

1. Choose **Graphs > Scatter plot**.
2. Put `wt` on the horizontal axis and `mpg` on the vertical one.
3. Tick **Add the straight-line (least squares) fit**.
4. Press **Run**.

The [Graph tab](graphs-dialogs) opens with the plot: heavier cars go fewer miles on a gallon. **Export** in the Graph tab saves the plot as PNG, SVG or PDF. See [the Graphs menu](graphs-dialogs).

## 5. Fit a model

1. Choose **Statistics > Linear models > Linear model**.
2. Choose `mpg` as the **Outcome**, and `wt` and `hp` as the **Predictors**.
3. Leave **Save the model as** at `model`.
4. Press **Run**.

Results shows R's summary of the model: each coefficient with its standard error, t value and p-value, then the R-squared and the F-statistic. The fitted model stays in R as `model`, and the [Objects tab](data-and-properties) lists it.

## 6. Ask the model more

1. Choose the **Objects** tab and right-click `model`.
2. Open its **Model** menu. It offers what works for a linear model: fit statistics, diagnostics and diagnostic plots, robust standard errors, tests of terms, marginal effects, and more.
3. Choose **Diagnostic plots** and press **Run**: the residuals against the fitted values, a normal Q-Q plot and the others show in the Graph tab.

## 7. Keep the work

1. Choose **Reports > Add plot to report** and press **Run**: the newest plot goes into the session's report.
2. Choose **Reports > Save report** and save it as a Word document or a web page.
3. Choose **File > Save project** and pick an empty folder. RCraft writes your script, R's objects (with `model`), the session's log and the package list there.

Next time, **File > Open project** brings it all back, on this or another computer.

## What you did, in R

Choose **File > Save session as**, then **R script**, and open the file in any editor. It holds every command that ran without error, in order: the example data, the summary, the plot, the model and the diagnostics. It runs in R on its own, with no RCraft.

Next: [your own data](gs-your-data).
