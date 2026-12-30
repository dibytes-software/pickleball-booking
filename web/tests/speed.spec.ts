import { NOW, SECRET } from './fixtures'
import { speedTests } from './speed'

speedTests({ evening: NOW, book: '/book?from=2027-03-03T11:00:00Z&hours=1&court=2', booking: async () => `/booking#${SECRET}` })
