# Variables, types and labels

A data frame is R's table: one row for each observation and one column, called a variable, for each thing measured. Every value in a column has the same type. This chapter says which types RCraft shows, how labels work, and how missing values are handled.

## Types

The [Variables tab](data-and-properties) gives each variable's type beside its name, and the box under the data frame's name lists only one kind at a time.

- **Numbers.** R stores most numbers as `double` (a decimal number) and whole numbers counted or read as such as `integer`. Statistics dialogs that need a number offer these.
- **Text.** R calls it `character`. A text variable can be used to split or group, and many dialogs turn it into categories when they need to.
- **Factors.** A factor holds categories, each value one of a fixed set of levels, in an order. The first level is the reference level a model compares the others with. **Data > Factor** changes the levels: **Reference level**, **Combine levels** and **Reorder levels**.
- **Logical.** `TRUE` or `FALSE`, as a condition gives.
- **Dates and times.** `Date` for a day, and `POSIXct` for a moment in time. **Data > Date > Text to date** turns text into dates.
- **Labelled.** A number with value labels, as read from Stata, SPSS or SAS.

Hold the mouse over a variable's name for its R class, its label and its value labels. **Data > Convert type** changes a variable's type.

## Variable labels and value labels

A **variable label** is a longer description of a variable, such as "Weight in thousands of pounds" for `wt`. It shows in Variables and [Current data](data-and-properties). **Data > Variable label** sets one.

**Value labels** say what each code of a variable means, such as `1 = Low; 2 = Medium; 3 = High`. The values themselves stay numbers, so models and tests use the codes. The [Data tab](data-and-properties) shows the labels, the codes, or both. **Data > Value labels** sets them, and **Data > Labelled to factor** turns a labelled variable into a factor whose levels are the labels.

Labels read from a `.dta` or `.sav` file come in with it, and **File > Stata, SPSS or SAS** writes them back out.

## Missing values

R marks a missing value `NA`, and the Data tab shows it in grey. Most R functions do not drop missing values by themselves; RCraft's dialogs do it for you where it is the usual thing, and say so:

- A model leaves out every row that is missing any variable it uses. The number of rows used is in its summary.
- A summary or test leaves out the missing values of each variable it uses.
- **Filter rows** leaves out the rows where its condition is missing, whether it keeps or drops.
- **Statistics > Descriptives > Missing-data patterns** shows how many values are missing and which tend to be missing together, and **Data > Drop missing values** drops the rows that have them.

Stata's extended missing values (`.a` to `.z`) are read as `NA`.

## The Conversion report

RCraft shows R's data through a copy of the table, made when R changes it. The **Conversion report**, under the Variables list, says when there is something to say: which columns came over as they were, which are shown as text only (a list column, say), and which could not be shown. The data in R is never changed by this.

## Names

R names may hold letters, digits, dots and underscores, and start with a letter. RCraft's dialogs accept any name a data file brings, such as `home town`, and write it in backticks in the code (`` `home town` ``) so R reads it whole.
