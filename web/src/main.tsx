import { QueryClientProvider } from '@tanstack/react-query'
import { StrictMode } from 'react'
import { createRoot } from 'react-dom/client'
import { createBrowserRouter } from 'react-router'
import { RouterProvider } from 'react-router/dom'
import { serverNow } from './lib/clock'
import { dayOf } from './lib/format'
import { dayQuery, queryClient } from './lib/queries'
import { routes } from './routes'
import './styles/index.css'

globalThis.asked ??= new Map() // a first.js that comes after the app has nothing to do any more

// The first page needs the venue and today's hours. Asked together they are there one round trip earlier.
if (location.pathname === '/') void queryClient.prefetchQuery(dayQuery(dayOf(serverNow())))

createRoot(document.getElementById('root')!).render(
  <StrictMode>
    <QueryClientProvider client={queryClient}>
      <RouterProvider router={createBrowserRouter(routes)} />
    </QueryClientProvider>
  </StrictMode>,
)
