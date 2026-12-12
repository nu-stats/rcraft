# Writes the format fixtures (P8.5.3 step 2): one small, made-up table saved
# once per file format, so the browser edition's R (webR) can be checked
# against desktop R reading the same files. Run once with desktop R 4.4.3 from
# this folder:
#
#   Rscript make.R
#
# Needs haven, writexl and arrow (all MIT or Apache-2.0, all already in CI).
# people.xls and people.dta are written by make_stata.do (Stata 19). No tool
# here writes SPSS portable (.por) files or SAS format catalogues
# (.sas7bcat), so those two are not covered.

people <- data.frame(
  id = 1:6,
  score = c(1.5, 2.25, NA, 4.125, 1000000.5, -3.75),
  name = c("Ana", "José", "Zoë", "", "Lee, Kim", "Quinn"),
  group = c(1, 2, 2, 1, NA, 2),
  when = as.Date(c("2024-01-02", "2024-02-29", NA, "1999-12-31", "2030-06-15", "1970-01-01")),
  stringsAsFactors = FALSE
)

write.csv(people, "people.csv", row.names = FALSE, fileEncoding = "UTF-8")
write.table(people, "people.tsv", sep = "\t", row.names = FALSE, fileEncoding = "UTF-8")
saveRDS(people, "people.rds")
save(people, file = "people.RData")
writexl::write_xlsx(people, "people.xlsx")
arrow::write_parquet(people, "people.parquet")
arrow::write_feather(people, "people.feather")

# value labels and a variable label for the formats that keep them
labelled <- people
labelled$group <- haven::labelled(people$group, c(control = 1, treated = 2))
attr(labelled$score, "label") <- "Test score"
haven::write_sav(labelled, "people.sav")
haven::write_sav(labelled, "people.zsav", compress = "zsav")
haven::write_xpt(people, "people.xpt", version = 8, name = "PEOPLE")
suppressWarnings(haven::write_sas(people, "people.sas7bdat"))
