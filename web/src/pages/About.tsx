import { Page } from '@/ui/Page'
import { Bar } from './Layout'

export default function About() {
  return (
    <Page title="About us" bar={<Bar />}>
      <h1 className="title">About us</h1>
    </Page>
  )
}
