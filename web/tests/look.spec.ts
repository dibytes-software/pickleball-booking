import { TODAY, tonight, venue } from './fixtures'
import { expect, settled, test } from './harness'
import { lookAt } from './look'

test('[design-floor] the look rules find what does not belong on a page', async ({ page, api }) => {
  api.on('GET /api/venue', venue()).on(`GET /api/days/${TODAY}`, tonight())
  await page.goto('/')
  await page.getByText('Book Court 2').waitFor()
  await settled(page)
  expect(await lookAt(page)).toEqual([])
  await page.evaluate(() => {
    const bad = document.createElement('section')
    bad.innerHTML = '<h1>Two</h1><button data-primary>Submit token</button><p>Wow! undefined</p><p>gold</p><p>odd</p><p>wide</p><p>type</p>' +
      '<p>Your reservations: ₱1200.00, ₱400.5, 300.00</p><p>On 6 March, on 5 Mar, at 19:00 or 7 pm</p><p>still</p><div><p>one<br>two</p><i>over it</i></div>'
    document.querySelector('main')!.append(bad)
    const [gold, odd, wide, type, , , still] = [...bad.querySelectorAll('p')].slice(1)
    bad.querySelector('div')!.style.position = 'relative'
    bad.querySelector('i')!.style.cssText = 'position: absolute; inset: 50% 0 0; background: #1f3633'
    still.style.cssText = 'transition: opacity 0.08s; animation: turn 1ms 1'
    gold.style.color = '#c59940'
    odd.style.cssText = 'color: #ff0000; background: #123456; border-radius: 7px; padding-top: 9px'
    wide.style.width = '2000px'
    type.style.cssText = 'font-family: Arial; font-size: 13px'
    ;(bad.querySelector('button') as HTMLElement).style.cssText = 'height: 20px; transition: box-shadow 1s'
    const line = document.querySelector<HTMLElement>('.bz-card .line-up')!
    line.style.width = `${line.offsetWidth + 8}px`
  })
  const found = (await lookAt(page)).join('\n')
  for (const fault of [
    'the page is', '2 h1 on the page', 'more than one main button', '"token" is not a word', 'sign that we do not use', 'a raw value',
    'words in gold', 'words in rgb(255, 0, 0)', 'background rgb(18, 52, 86)', 'corner of 7px', 'paddingTop of 9px', 'typeface Arial',
    'letters of 13px', '20px high to press', 'box-shadow moves', '8px wider than its card',
    '"reservation" is not a word', 'pesos not like ₱1,200.00 in "Your reservations: ₱1200', '₱400.5', 'an amount without the peso sign', '6 March', 'on 5 Mar',
    'a time not like 5:12 PM', 'a time without AM or PM', 'covered by <i class=""> "over it"', 'opacity moves', 'the animation turn',
  ]) expect.soft(found).toContain(fault)
})

test('[design-conformance] a peso sign whose font file does not load is found', async ({ page, api }) => {
  api.on('GET /api/venue', venue()).on(`GET /api/days/${TODAY}`, tonight())
  await page.route('**/Montserrat-peso.woff2', (route) => route.abort())
  await page.goto('/')
  await page.getByText('Book Court 2').waitFor()
  await settled(page)
  expect(await lookAt(page)).toEqual([expect.stringContaining('the peso sign does not come from our file of Montserrat')])
})
