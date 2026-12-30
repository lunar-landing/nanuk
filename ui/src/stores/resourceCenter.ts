import { defineStore } from 'pinia'

export type ResourceKind = 'plugins' | 'pets'

export const useResourceCenterStore = defineStore('resourceCenter', {
  state: () => ({
    open: false,
    kind: 'plugins' as ResourceKind,
  }),
  actions: {
    show(kind: ResourceKind = 'plugins') {
      this.kind = kind
      this.open = true
    },
    close() {
      this.open = false
    },
  },
})
