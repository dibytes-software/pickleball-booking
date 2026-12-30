import { Page } from '@/ui/Page'
import { Bar } from './Layout'

export default function Book() {
  return (
    <Page title="Your details" bar={<Bar />}>
      <h1 className="title">Your details</h1>
    </Page>
  )
}
