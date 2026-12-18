# Your own data

**File > Use my file** reads a data file into R as a data frame. It looks at the file first and shows you what it found, so you can check before anything is read.

![Use my file on a comma-separated file: what the file looks like, how it will be read, the name for the data, and R's own preview of the first rows](images/import-dialog.png)

## The files it reads

- **Delimited text**: comma-separated (`.csv`), tab-separated (`.tsv`, `.tab`), pipe-separated (`.psv`) and other delimited text (`.txt`, `.dat`).
- **Excel**: `.xlsx`, `.xlsm` and `.xls`, one sheet at a time. This needs the readxl package, which the dialog offers to install.
- **Stata, SPSS and SAS**: `.dta`, `.sav`, `.zsav`, `.por`, `.sas7bdat` and `.xpt`, with their variable labels and value labels kept. This needs the haven package, which the dialog offers to install.
- **Parquet and Feather**: `.parquet` through the nanoparquet package, `.feather` and `.arrow` through the arrow package.
- **R data**: `.rds` (one object, back exactly as it was saved), and `.RData` or `.rda` (every object in the file).
- **Packed files**: any of these inside a `.zip`, `.gz`, `.bz2`, `.xz`, `.zst` or `.tar` file. The data file is unpacked next to the archive and R reads that copy.

## Step by step

1. Choose **File > Use my file**, then **Browse** to pick the file. Files you opened before are listed under **Recent files**.
2. RCraft says what kind of file it is and what it looks like. For text that means the delimiter, whether the first row holds names, how many columns there are, and the text's encoding. **Look at file** shows the first lines as they are.
3. Check the settings. For delimited text they are the **Delimiter**, **Quotes**, **Decimal mark**, **Text encoding**, **Skip lines at the top**, **Missing values** (the codes that mean missing, such as an empty field or `NA`), whether the **first row holds the variable names**, whether to **trim spaces**, and whether to read **text as factors**. For Excel, pick the sheet.
4. **Name for the data** is the name the data frame gets in R. It starts as the file's name, made into a name R accepts.
5. **Preview** asks R to read the first rows with these settings, and shows them as R read them.
6. Press **Import**. The data frame appears in Variables, and the line of R that read it goes into Results, History and the session's script.

A file that cannot be read says why in plain words, with R's own message under it. Nothing is changed on disk: RCraft only reads the file.

## Labels from Stata, SPSS and SAS

A `.dta` or `.sav` file keeps its labels. Variables lists each variable's label beside its name, and a variable with value labels shows the labels in the [Data tab](data-and-properties) (**Show labelled values as** switches to the codes, or both). **Data > Labelled to factor** turns a labelled variable into a factor whose levels are its labels. See [variables and labels](u-variables).

The **Conversion report** under the Variables list says what came over from R as it was, what is shown as text only, and what was dropped.

## Saving data out

The File menu also writes the data frame in use to a file:

- **Text file**: comma- or tab-separated text.
- **Excel workbook**: an `.xlsx` file (with the writexl package).
- **Stata, SPSS or SAS**: `.dta`, `.sav` or `.xpt`, with labels (with haven).
- **R data**: an `.rds` file, which Use my file opens again exactly as it was.
- **Parquet**, with the nanoparquet package.
- **Feather**, with the arrow package.
- **Save workspace**: every object in R's workspace in one `.RData` file.

Each shows the R it will run, like every other dialog. None writes over a file that is already there unless you tick **Replace**.

## The working folder

R reads and writes files relative to its working folder, which the status line shows. **Session > Working folder** changes it. Opening a project moves it to the project's folder.

Next: [getting help](gs-help).
