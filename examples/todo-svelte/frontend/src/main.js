import { createInertiaApp } from '@inertiajs/svelte'

createInertiaApp({
  // `ctx.page("Todos/Index", ...)` shows ./pages/Todos/Index.svelte.
  resolve: (name) => {
    const pages = import.meta.glob('./pages/**/*.svelte', { eager: true })
    return pages[`./pages/${name}.svelte`]
  },
})
