<script>
  import { router, useForm } from '@inertiajs/svelte'

  let { todos } = $props()

  const form = useForm({ title: '' })

  function add(event) {
    event.preventDefault()
    form.post('/todos', { onSuccess: () => form.reset() })
  }
</script>

<main>
  <h1>Todos</h1>

  <form onsubmit={add}>
    <input bind:value={form.title} placeholder="What needs doing?" aria-label="Title" />
    <button disabled={form.processing}>Add</button>
    {#if form.errors.title}
      <p class="error">Title {form.errors.title}.</p>
    {/if}
  </form>

  <ul>
    {#each todos as todo (todo.id)}
      <li>
        <label class:done={todo.completed}>
          <input
            type="checkbox"
            checked={todo.completed}
            onchange={() => router.patch(`/todos/${todo.id}`, {}, { preserveScroll: true })}
          />
          {todo.title}
        </label>
        <button onclick={() => router.delete(`/todos/${todo.id}`)} aria-label="Delete">×</button>
      </li>
    {:else}
      <li class="empty">Nothing to do.</li>
    {/each}
  </ul>
</main>

<style>
  main {
    max-width: 32rem;
    margin: 3rem auto;
    font-family: system-ui, sans-serif;
  }
  form {
    display: flex;
    flex-wrap: wrap;
    gap: 0.5rem;
  }
  input:not([type]) {
    flex: 1;
  }
  .error {
    width: 100%;
    margin: 0;
    color: #b91c1c;
  }
  ul {
    padding: 0;
    list-style: none;
  }
  li {
    display: flex;
    justify-content: space-between;
    padding: 0.5rem 0;
    border-bottom: 1px solid #e5e5e5;
  }
  .done {
    text-decoration: line-through;
    color: #888;
  }
  .empty {
    color: #888;
  }
</style>
