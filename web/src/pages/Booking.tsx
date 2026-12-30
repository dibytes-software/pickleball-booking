import { Page } from '@/ui/Page'
import { Bar } from './Layout'

export default function Booking() {
  return (
    <Page title="My booking" bar={<Bar />}>
      <h1 className="title">My booking</h1>
    </Page>
  )
}
