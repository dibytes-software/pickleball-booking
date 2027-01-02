import type { Day, DiscountKind, Method, Moment, Money, PaymentAccount } from './api'

const HOUR = 3_600_000
const DAY = 24 * HOUR
/** Index 0 is Sunday; an OpeningDay's weekday % 7 fits. */
export const WEEKDAYS = ['Sunday', 'Monday', 'Tuesday', 'Wednesday', 'Thursday', 'Friday', 'Saturday']
const MONTHS = ['Jan', 'Feb', 'Mar', 'Apr', 'May', 'Jun', 'Jul', 'Aug', 'Sep', 'Oct', 'Nov', 'Dec']

// ---- money: strings with two decimals, added up in centavos, never as floats

const centavos = (money: Money) => Math.round(Number(money) * 100)
const inPesos = (sum: number): Money => {
  const digits = String(Math.abs(sum)).padStart(3, '0')
  return `${sum < 0 ? '-' : ''}${digits.slice(0, -2)}.${digits.slice(-2)}`
}
export const add = (amounts: Money[]): Money => inPesos(amounts.reduce((total, amount) => total + centavos(amount), 0))
export const minus = (one: Money, other: Money): Money => inPesos(centavos(one) - centavos(other))
/** "₱1,200.00", wherever money is paid or recorded. "-₱400.00" when more went out than came in. */
export const peso = (money: Money) => {
  const [whole, cents = '00'] = money.replace('-', '').split('.')
  return `${money.startsWith('-') ? '-' : ''}₱${whole.replace(/\B(?=(\d{3})+$)/g, ',')}.${cents}`
}
/** "₱400", only for hour pieces and totals of whole pesos before anything is paid. */
export const shortPeso = (money: Money) => peso(money).replace(/\.00$/, '')

// ---- days and hours: what the clocks in Manila show, which every browser knows

const numeric = 'numeric'
const clock = new Intl.DateTimeFormat('en-US', {
  timeZone: 'Asia/Manila', hourCycle: 'h23', year: numeric, month: numeric, day: numeric, hour: numeric, minute: numeric, second: numeric,
})
/** That, as if it were UTC. */
const manila = (moment: Moment | number) => {
  const shown = clock.format(typeof moment === 'number' ? moment : Date.parse(moment)) // "3/6/2027, 19:00:00"
  const [month, day, year, hour, minute, second] = shown.split(/\D+/).map(Number)
  return new Date(Date.UTC(year, month - 1, day, hour, minute, second))
}
const onDay = (day: Day) => new Date(`${day}T00:00:00Z`)

/** A day as an address or a file writes it, not "2027-03-1x" and not 31 February. */
export const isDay = (text: string): boolean => {
  const at = Date.parse(text)
  return !Number.isNaN(at) && new Date(at).toISOString().slice(0, 10) === text
}

export const dayOf = (moment: Moment | number): Day => manila(moment).toISOString().slice(0, 10)
export const addDays = (day: Day, count: number): Day => new Date(onDay(day).getTime() + count * DAY).toISOString().slice(0, 10)
/** 1 is Monday, 7 is Sunday, as in OpeningDay. */
export const weekday = (day: Day) => onDay(day).getUTCDay() || 7
export const weekdayName = (day: Day) => WEEKDAYS[onDay(day).getUTCDay()]
export const hourOf = (moment: Moment) => manila(moment).getUTCHours()
/** The moment at which an hour of a day starts; 24 is midnight at its end. */
export const momentOf = (day: Day, hour: number): Moment => {
  const shown = onDay(day).getTime() + hour * HOUR
  const near = shown - 8 * HOUR
  return new Date(near + shown - manila(near).getTime()).toISOString().replace('.000Z', 'Z')
}

/** "Sat 6 Mar" */
export const shortDay = (day: Day) => {
  const date = onDay(day)
  return `${WEEKDAYS[date.getUTCDay()].slice(0, 3)} ${date.getUTCDate()} ${MONTHS[date.getUTCMonth()]}`
}
/** "Sat 6 Mar 2027", where the year matters. */
export const dayWithYear = (day: Day) => `${shortDay(day)} ${day.slice(0, 4)}`
/** "7 PM", for opening hours; 24 is "12 midnight". */
export const clockHour = (hour: number) =>
  hour === 24 ? '12 midnight' : `${hour % 12 || 12} ${hour % 24 < 12 ? 'AM' : 'PM'}`
/** "5:12 PM" */
export const time = (moment: Moment | number) => {
  const date = manila(moment)
  return clockHour(date.getUTCHours()).replace(' ', `:${String(date.getUTCMinutes()).padStart(2, '0')} `)
}
/** "7 to 8 PM" in one piece; "11 AM to 1 PM" may break beside "to". For the screen: the spaces inside are no-break ones. */
export const hoursLabel = (starts: Moment, ends: Moment) => {
  const [from, half] = clockHour(hourOf(starts)).split(' ')
  const to = clockHour(hourOf(ends) || 24)
  return to.endsWith(half) ? whole(`${from} to ${to}`) : `${whole(`${from} ${half}`)} to ${whole(to)}`
}
/** "Court 2" in a sentence: the last word never stands alone on the next line. */
export const tied = (words: string) => words.replace(/ (?=\S+$)/, '\u00a0')
/** A phone or account number, or a time: never cut in the middle. */
export const whole = (number: string) => number.replaceAll(' ', '\u00a0')
/** "Sat 6 Mar, 7 to 8 PM" */
export const when = (starts: Moment, ends: Moment) => `${shortDay(dayOf(starts))}, ${hoursLabel(starts, ends)}`
/** "Tonight", "Today", "Tomorrow" or "Sat 6 Mar", seen from `now`. */
export const dayWord = (starts: Moment, now: number) => {
  const day = dayOf(starts)
  if (day === dayOf(now)) return hourOf(starts) >= 17 ? 'Tonight' : 'Today'
  return day === addDays(dayOf(now), 1) ? 'Tomorrow' : shortDay(day)
}
export const endOf = (hours: Moment[]): Moment =>
  new Date(Date.parse(hours[hours.length - 1]) + HOUR).toISOString().replace('.000Z', 'Z')
/** "14:32" */
export const minutesLeft = (milliseconds: number) => {
  const seconds = Math.max(0, Math.ceil(milliseconds / 1000))
  return `${Math.floor(seconds / 60)}:${String(seconds % 60).padStart(2, '0')}`
}

// ---- words

/** "0917 123 4567" and "+63 917 123 4567", as people read them out. A number from elsewhere stays as it is. */
export const grouped = (phone: string) => phone.replace(/^(\+63)?(\d{3,4})(\d{3})(\d{4})$/, '$1 $2 $3 $4').trim()

export const METHODS: Record<Method, string> = { cash: 'Cash', gcash: 'GCash', maya: 'Maya', bank: 'Bank' }
export const accountName = (account: PaymentAccount) => account.bank_name ?? METHODS[account.method]
export const DISCOUNTS: Record<DiscountKind, string> = {
  senior: 'Senior citizen',
  pwd: 'PWD',
  athlete: 'National athlete or coach',
  valor: 'Medal of Valor',
}
