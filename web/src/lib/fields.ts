import { z } from 'zod'

// "What each field accepts" in the requirements. Each sentence says how to mend it. The server checks again.

z.config({ jitless: true }) // zod would try to build code from text, which our content policy refuses

export const between = (least: number, most: number, say: string) => z.string().trim().min(least, say).max(most, say)
/** Without the spaces and dashes that people type into numbers. */
export const plain = (text: string) => text.replace(/[\s-]/g, '')

export const personName = between(2, 80, 'Type your name, 2 to 80 characters.')
/** Somebody else's, typed by the staff. */
export const theirName = between(2, 80, 'Type the name, 2 to 80 characters.')
export const email = z
  .string()
  .trim()
  .min(1, 'Type an email address.')
  .max(254, 'This address is too long. Type one address with up to 254 characters.')
  .pipe(z.email('This address is not complete. It looks like ana@example.com.'))
export const mobile = z
  .string()
  .transform(plain)
  .pipe(z.string().regex(/^(09\d{9}|\+\d{8,15})$/, 'Type 09 and 9 more digits, or + and the number with its country code.'))
export const referenceNumber = z
  .string()
  .trim()
  .refine((typed) => /^[a-z0-9]{4,40}$/i.test(plain(typed)), 'Type the reference number of your payment, 4 to 40 letters and digits.')
export const discountId = z
  .string()
  .trim()
  .regex(/^[a-z0-9-]{3,40}$/i, 'Type the ID number on the card, 3 to 40 letters, digits and dashes.')
export const companyName = between(2, 120, "Type the company's name, 2 to 120 characters.")
export const companyAddress = between(5, 200, "Type the company's address, 5 to 200 characters.")
export const tin = z
  .string()
  .transform(plain)
  .pipe(z.string().regex(/^\d{9,14}$/, 'The TIN is needed for a company invoice: 9 to 14 digits.'))
/** "400", "400.5" and "₱1,200.00" become "400.00", "400.50" and "1200.00". "400,00" is refused: it is not 40,000. */
export const amount = z
  .string()
  .transform((typed) => typed.replace(/[₱\s]/g, '').replace(/,(?=\d{3}(\D|$))/g, ''))
  .pipe(z.string().regex(/^\d{1,7}(\.\d{1,2})?$/, 'Type an amount such as 400.00.'))
  .transform((digits) => Number(digits).toFixed(2))
/** The number printed on an invoice of the paper booklet. */
export const paperNumber = z.string().trim().regex(/^[A-Za-z0-9-]{1,20}$/, 'Type the number on the paper: letters, digits and dashes.')
export const day = z.iso.date('Choose a day.')
/** For a field that may stay empty: null then. */
export const maybe = <Schema extends z.ZodType>(field: Schema) =>
  z.preprocess((typed) => (typeof typed === 'string' && typed.trim() === '' ? null : typed), field.nullable())
export const reason = between(5, 300, 'Write the reason, 5 to 300 characters.')
export const picture = z
  .file()
  .min(1, 'Add the screenshot of your payment.')
  .max(10 * 1024 * 1024, 'This picture is larger than 10 MB. Take a new screenshot and add that one.')
  .mime(['image/jpeg', 'image/png', 'image/webp'], 'This file is not a JPG, PNG or WebP picture. Add a screenshot.')
export const password = z.string().min(1, 'Type your password.')
/** Never trimmed: every character counts. */
export const newPassword = z.string().min(12, 'Choose a password with at least 12 characters.')
/** From the authenticator app, or a backup code. Spaces and dashes come along when someone pastes. */
export const code = z
  .string()
  .transform((typed) => typed.replace(/[^a-z0-9]/gi, ''))
  .pipe(z.string().min(6, 'Type the 6 digits from your authenticator app, or a backup code.'))
