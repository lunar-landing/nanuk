import { defineStore } from 'pinia'

export type ResourceKind = 'themes' | 'plugins' | 'pets'

export const useResourceCenterStore = defineStore('resourceCenter', {
  state: () => ({
    open: false,
    kind: 'themes' as ResourceKind,
  }),
  actions: {
    show(kind: ResourceKind = 'themes') {
      this.kind = kind
      this.open = true
    },
    close() {
      this.open = false
    },
  },
})
