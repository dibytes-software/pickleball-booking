import { TODAY, tonight, venue } from './fixtures'
import { expect, test } from './harness'
import { lookAt } from './look'

test('[design-floor] the look rules find what does not belong on a page', async ({ page, api }) => {
  api.on('GET /api/venue', venue()).on(`GET /api/days/${TODAY}`, tonight())
  await page.goto('/')
  await page.getByText('Book Court 2').waitFor()
  expect(await lookAt(page)).toEqual([])
  await page.evaluate(() => {
    const bad = document.createElement('section')
    bad.innerHTML = '<h1>Two</h1><button data-primary>Submit token</button><p>Wow! undefined</p><p>gold</p><p>odd</p><p>wide</p><p>type</p>'
    document.querySelector('main')!.append(bad)
    const [gold, odd, wide, type] = [...bad.querySelectorAll('p')].slice(1)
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
  ]) expect.soft(found).toContain(fault)
})
