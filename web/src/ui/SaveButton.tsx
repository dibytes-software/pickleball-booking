import { queryOptions, useQuery } from '@tanstack/react-query'
import { useState } from 'react'
import { file } from '@/lib/http'
import { save } from '@/lib/save'
import { Button, type ButtonProps } from './Button'
import { Warning } from './states'

/** A picture or a PDF. It never changes under its address, and lives in memory only. */
export const fileQuery = (path: string, as?: string) =>
  queryOptions({ queryKey: ['file', path, as], queryFn: () => file(path, { as }), staleTime: Infinity })

/** Puts a file on the device. A picture is loaded beforehand, because a phone opens its share sheet only right after a
 *  press. A PDF is a download and is fetched when it is asked for. */
export function SaveButton({ path, as, name, children, ...button }: Omit<ButtonProps, 'name' | 'busy' | 'onClick'> & {
  path: string
  as?: string
  /** Name of the file on the device. */
  name: string
}) {
  const content = useQuery({ ...fileQuery(path, as), enabled: !name.endsWith('.pdf') })
  const [pressed, setPressed] = useState(false)
  const press = async () => {
    setPressed(true)
    const ready = content.data ?? (await content.refetch()).data
    if (ready) await save(ready, name)
  }
  return (
    <>
      <Button {...button} busy={pressed && content.isFetching && 'Loading'} onClick={press}>
        {children}
      </Button>
      {pressed && content.error && !content.isFetching && <Warning>{content.error.message}</Warning>}
    </>
  )
}
