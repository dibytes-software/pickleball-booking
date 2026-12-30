import type { ApiError } from '@/lib/http'
import { Button } from '@/ui/Button'
import { Warning } from '@/ui/states'

type Paged = { hasNextPage: boolean; isFetchingNextPage: boolean; isFetchNextPageError: boolean; error: ApiError | null; fetchNextPage: () => unknown }

/** The way to the next 50 lines of a list. */
export const More = ({ query }: { query: Paged }) =>
  query.hasNextPage && (
    <>
      {query.isFetchNextPageError && <Warning>{query.error?.message}</Warning>}
      <Button busy={query.isFetchingNextPage && 'Loading'} onClick={() => query.fetchNextPage()}>
        Show 50 more
      </Button>
    </>
  )
