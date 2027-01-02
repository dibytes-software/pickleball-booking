# More questions for the accountant

These follow the eight questions in `forge/requirements-261230-1357/accountant-questions.pdf`. They came up while the
app was built, on 31 December 2026. The app works either way; the answers may change a line on a paper or in a list.
We need them before the first emailed invoice.

**9. Which amount stands on the line "Sales free of VAT" of a senior's invoice?**
A senior books a court for ₱400.00. The invoice shows ₱357.14 before VAT, less ₱71.43 discount, total ₱285.71.
On the line "Sales free of VAT" the app prints ₱285.71, the amount after the discount. Or should it be ₱357.14?

**10. Does the number range on the BIR certificate also cover credit memos?**
Invoices and credit memos each count in their own series. If the certificate names only a range for invoices, which
range do we print on a credit memo?

**11. How do we give money back for a sale that has a paper invoice?**
Before the permit arrives, invoices are written by hand. The app records the refund, but it does not make a credit memo
for a paper invoice, so the sales list shows no negative line, and an approval that was undone drops out of the list.
Do we write a paper credit memo and keep that beside the list? And once the app sends its own invoices, may an electronic
credit memo correct a paper invoice by naming its number?
One case can change a list you already have: a senior pays ₱285.71 in March, comes in April without the card and pays
the full ₱400.00. The paper invoice of March is cancelled and a new one written. The app then takes ₱285.71 off March and
shows ₱400.00 in April. Is that right, or must March stay as it was, with a correction in April?

**12. Does a sale need a paper invoice if all the money was given back before it was written?**
The app still lists it as "paper number missing".

**13. In which month does a paper invoice belong in the sales list?**
The app uses the day the payment was approved and shows the date of the paper invoice in a column of its own. The two can
fall in different months.

## Only if the app serves more than one venue

**14. Does each venue need its own certificate and permit, also when they belong to the same company?**
The app gives each venue its own TIN, branch code, certificate, permit and number range, and its own series of invoices.
Two branches of one company would each start with invoice number 1. May they, or must the numbers of one company never
repeat?

**15. What do we file if a venue belongs to somebody else?**
Then we supply invoicing software to another business. Do we need an accreditation or a sworn statement as its supplier,
and who signs which paper? We need the answer before that venue sends its first emailed invoice.
