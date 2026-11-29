# The Graphs menu

The Graphs menu draws plots of the data frame shown in Variables. Its dialogs work like every other: choose the variables, read the R that will run, and press **Run**. They write base R graphics, so they need no package (the Plot builder, below, writes ggplot2). Each has an optional **Title**; left empty, the title names the variables.

![The Histogram dialog for mpg, with the R it will run](images/dialog-histogram.png)

## One variable

- **Histogram**: bars counting the rows in each range of a number variable. Choose how the bars are set, or how many there are, and draw a density curve over them if you want.
- **Density plot**: a smooth curve of how a number variable's values are spread, one curve per group if you choose a group.
- **Box plot**: the median, quartiles and outliers, one box per group if you choose a group.
- **Bar chart**: a bar for each value of a categorical variable, as counts or percentages. Missing values are left out.
- **Normal Q-Q plot**: a number variable against a normal distribution; points near the line mean the values look normal. The Shapiro-Wilk test is under [Statistics](statistics-dialogs).

## Two variables

- **Scatter plot**: one point per row, with a straight-line (least squares) fit or a smooth (lowess) curve if you want them, coloured or split by a group.
- **Line plot**: a number variable joined by a line in the order of the horizontal variable, a time say, with a point at each row if you want.

Rows missing either value are left out of both.

## Several variables

- **Scatter plot matrix**: every pair of the chosen number variables, in one grid.
- **Heatmap**: a grid of coloured cells, either the correlation of each pair of variables (the number can be written in each cell) or each row's values, standardised. Alike variables can be put next to each other.

A plot of time series is under Statistics > Time series > **Time-series plot**.

## Plot builder

**Graphs > Plot builder** builds a ggplot2 picture piece by piece, and needs the ggplot2 package (RCraft offers to install it).

- **Kind of plot**: points, a line, bars (counting the rows), columns (heights from a variable), a histogram, a density, a box plot, or a smooth (a straight line or a loess curve, with or without its confidence band).
- **Horizontal axis**, **Vertical axis**, **Colour by**, **Fill by**, **Group by**: the variables behind the picture. Bars, histograms and densities count the rows, so they take only a horizontal variable; a box plot takes a vertical one and, if you like, a group for the horizontal.
- **Second layer**: a smooth, points or a line drawn over the first with the same variables, a smooth over points say.
- **Panels**: none, one panel for each value of a variable (wrap), or a grid of two variables.
- **Theme**, **Title** and the axis labels.

Each of these is optional and leaves the picture as it was until you use it:

- **Height of a column** (Columns only): draw the mean, median, sum, smallest or largest of the vertical variable for each horizontal value, instead of stacking the values.
- **Jitter the points**: moves overlapping points a little, the same way every time.
- **Error bars**: for Points, Lines, or Columns whose height is the Mean. Draws the mean of the vertical variable at each horizontal value (and each colour or group) with a bar of one standard error, the 95% confidence interval of the mean, or one standard deviation. It needs a number on the vertical axis.
- **Colour palette**: Viridis (colour-blind friendly, any variable); the Brewer qualitative palettes Set1, Set2, Set3, Dark2, Paired, Pastel1, Pastel2 and Accent, and greys, for a category variable; and the Brewer sequential palettes Blues, Greens, Oranges, Purples and Reds, for a number (blended, darkest for the largest) or for categories in order. It applies to the variable under Colour by or Fill by. A Brewer palette for categories holds 8 to 12 colours (Set1 and Pastel1 nine, Set3 and Paired twelve): with more categories than that ggplot2 draws the rest grey, so use Viridis then.
- **Horizontal scale** and **Vertical scale**: linear, log (base 10) or square root, for number variables.
- **Swap the axes**: horizontal bars and boxes.
- **Another layer or setting (R)**: any ggplot2 piece, added last, for example `geom_hline(yintercept = 0)` or `theme(legend.position = "top")`. A leading ggplot2 function needs no `ggplot2::`; write the package name before any other.

The R it writes has each piece on its own line, joined with `+`, so you can copy it and keep adding to it.


## The Graph tab

A plot shows in the Graph tab, which opens by itself when one is drawn.

![The Graph tab showing a histogram of mpg](images/graph-histogram.png)

- **◀ Older** and **Newer ▶** step through the plots of the session.
- **Fit** fits the whole plot in the pane; **−** and **+** make it smaller and larger (so do Ctrl and the mouse wheel over the plot); the percentage shows it at its own size.
- **Copy** puts the plot on the clipboard as a picture, and **Save as PNG** writes it to a file.
- **Export** (also Graphs > **Export plot**) saves it as PNG, SVG or PDF, at a size and resolution you choose.

To put a plot in the session's report, see [projects and reporting](projects-and-reporting).
