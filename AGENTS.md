# AGENTS.md

## Working Principles

- **Read Before Acting:** Read relevant files before editing or answering; never guess file paths, symbols, or behavior.
- **Ask on Ambiguity:** If a request has multiple interpretations that lead to different implementations—or has an obvious flaw—stop and ask instead of picking silently.
- **No Unrequested Scope:** Build only what was asked; no unrequested features, speculative abstractions, or refactoring unrelated code.
- **Clean Up Your Own Mess:** Remove unused imports, variables, or code created by your changes; leave pre-existing dead code untouched (mention it if noticed).

## Guardrails & Reporting

- **Comments:** Add none unless logic is complex or function arguments are non-obvious; don't edit or remove existing comments unless directly related to your change.
- **Git:** Never discard existing user changes; never commit, push, or run destructive commands (`reset --hard`, `clean -fd`, force `checkout`) without explicit approval.
- **Commit Messages:** Use Conventional Commits in English, e.g., `feat: generate Logseq notes`, `fix: reject invalid video URLs`, or `chore: update dependencies`.
- **Workspace:** Keep all file operations and side effects inside the project root (no `../`, absolute paths, symlinks, scripts, or sub-agents to escape it); don't touch global/system config or other projects, and ask when unsure.
- **Verify & Report:** Never claim success without running an actual check (tests, build, lint, or command run); briefly report changes, affected files, checks run, and flag any failures or unverified items.

# Rust Module Organization and Naming Conventions

## Module Boundaries

- Organize modules by **domain concept or processing stage**, not by technical role.
- Each module represents one concept. It owns its types, functions, errors, and implementation details, exposing only a narrow interface.
- Before adding a type or function, ask "Which concept does this belong to?" Place it in the module that owns that concept.
- Describe each module's responsibility in one sentence without using "and". If you can't, reconsider the concept.
- A change in requirements should affect only a few modules. If changes routinely span many modules, revisit the boundaries.
- Keep data types and the behavior that operates on them in the same module. Don't split them into data-only and function-only modules.
- Modules interact through types. Dependencies must form a directed acyclic graph. If a cycle arises, extract a smaller, more specific underlying concept rather than creating a `common` module.

## Prohibited Module Layouts

- Layers by technical role: `controllers/`, `services/`, `repositories/`, `handlers/`, `managers/`
- Groups by kind of declaration: `models/`, `types/`, `entities/`, `enums/`, `traits/`, `constants/`, `errors/`
- Catch-all directories: `utils/`, `helpers/`, `common/`, `misc/`, `shared/`, `base/`

## Naming

- Use **nouns** that name concepts for modules: `parser`, `config`, `session`, `diagnostic`.
- Use snake_case for module names. Use the singular unless the module represents a collection of items of the same kind.
- Be specific. Prefer `span` and `diagnostic` over `core`, `common`, and `support`.
- Name types after actual domain concepts. Avoid role-based suffixes such as `XxxManager`, `XxxService`, `XxxHelper`, `XxxHandler`, `XxxFactory`, `XxxImpl`, and `XxxUtil`.
- Don't repeat the module name: use `parser::Error`, not `parser::ParserError`; `config::load`, not `config::load_config`.
- Use verbs for functions: `parse`, `compile`, `resolve`. Use `new`, `from_*`, or `with_*` for constructors and `to_*`, `into_*`, or `as_*` for conversions.
- For ordinary getters, use the field name without a `get_` prefix: `name()`, not `get_name()`.

## Files and Directories

- Keep small modules in a single file, `foo.rs`. For modules with submodules, use either `foo.rs` alongside `foo/` or `foo/mod.rs`. Choose one convention for the entire project.
- Limit module entry points to submodule declarations, `pub use` re-exports, and module-level documentation. Keep implementations out of them.
- Organize submodules by **concept** as well (e.g., `parser/lexer.rs`, `parser/ast.rs`), not by types, functions, or constants.
- Split a file only when it grows too large or covers multiple independent concerns, not just to make the layout look tidy.
- Keep submodules private by default. The parent module decides what to re-export. External callers should not use internal paths such as `a::internal::X`.

## Pre-commit Checklist

- [ ] No prohibited directory or naming patterns are present.
- [ ] The concept behind each new module can be described in one sentence.
- [ ] Types live in the modules that own their concepts, not in a central collection.
- [ ] No redundant prefixes or suffixes appear (e.g., `parser::ParserError`).
- [ ] Module dependencies are acyclic.
