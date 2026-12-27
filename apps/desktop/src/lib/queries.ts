import { type UseQueryOptions, useMutation, useQuery, useQueryClient } from "@tanstack/react-query"
import { toast } from "sonner"
import { errorText } from "./copy"
import { type CoreError, core, type Methods } from "./core"

export function useCore<M extends keyof Methods>(
  method: M,
  params: object = {},
  options: Pick<UseQueryOptions<Methods[M], CoreError>, "enabled" | "refetchInterval"> = {},
) {
  return useQuery<Methods[M], CoreError>({
    queryKey: [method, params],
    queryFn: () => core(method, params),
    placeholderData: (old) => old,
    ...options,
  })
}

/** Runs a change, then refreshes every screen, because one change can show up on all of them. */
export function useAct<M extends keyof Methods>(method: M, onDone?: (result: Methods[M]) => void) {
  const client = useQueryClient()
  return useMutation<Methods[M], CoreError, object | undefined>({
    mutationFn: (params) => core(method, params ?? {}),
    onSuccess: async (result) => {
      onDone?.(result)
      await client.invalidateQueries()
    },
    onError: (e) => {
      const text = errorText(e)
      toast.error(text.title, { description: text.help })
      // A refusal often means the screen was out of date.
      return client.invalidateQueries()
    },
  })
}

/** Agents the user can choose from: on this machine and not hidden in Settings. */
export function useAgents() {
  const agents = useCore("agents")
  const settings = useCore("settings")
  const hidden = settings.data?.hiddenAgents ?? []
  return agents.data?.filter((a) => a.present && a.id !== "shared" && !hidden.includes(a.id))
}
