# Coordinated history cleanup

The tracked cleanup does not remove earlier Git objects, refs, commit messages, or
copies in other clones. Do not perform this procedure in a pooled worktree or the
shared Git directory. It requires a separate coordinated decision after the cleanup
lands.

1. Inventory all linked worktrees, branches, tags, pending tasks, remotes and external
   clones. Include every stash reflog entry, not just the current `refs/stash` tip.
   Pause writes and settle or preserve every pending branch; agree on a cutoff,
   owner, recovery plan and a communication window with all maintainers.
2. Make a verified, access-controlled backup outside every checkout, including all refs,
   reflog history and Git/worktree metadata, and retain the separate private tool archive.
   Test restoration in an isolated location. Record ref names and object IDs.
   Do not expire reflogs or prune the original during candidate preparation.
3. Create an isolated mirror from the complete agreed ref set, then a separate candidate
   copy. Use a reviewed history-filtering tool on the candidate only. Inventory historical
   paths and text case-insensitively, including renamed automation, provenance, publisher
   names and obsolete paths. Seed temporary candidate refs for all saved stash commits
   and detached worktree heads so filtering covers them. Keep the sensitive match terms
   and mappings in private storage.
4. Filter all historical versions of the removed automation and run ledgers by every
   historical path. Review retained-file text replacements or removals in context so source
   citations and independent tests survive and old comparison claims are not recast as
   independently verified answers. Rewrite affected commit and tag messages as well. Include
   every branch and tag agreed in the inventory; preserve a private old-to-new ref mapping.
5. Audit every candidate ref, commit message, historical path and stored object for the private match
   terms and historical aliases, including case variants and binary content. Inspect filter
   results and ref coverage, run `git fsck`, check representative historical and current
   trees, and run the project checks on the candidate tip. Document any unresolved matches;
   an empty text search alone does not prove all historical objects or external copies clean.
   A verified clean blob may reuse its object ID in later audits when object integrity and
   copied pack hashes are verified; new or changed objects must be scanned. Compare tip
   trees to prove the rewrite preserved the already-tested source when that is the scope.
6. Have maintainers review the candidate and coordinate replacement of shared refs and all
   linked worktrees and pending task bases. Plan re-cloning or carefully rebasing work against
   the new IDs, and prevent old clones from reintroducing old objects. Handle any remote and
   hosting-provider caches separately. Perform replacement through the agreed coordinated
   migration process. Update refs with expected-old-ID checks, synchronize clean worktree
   indexes and translate every stash reflog entry while retaining its order and metadata.
   Archive obsolete reflogs and the original object store privately, then verify shared
   connectivity, all stored objects, worktree cleanliness and stash preservation. Remove
   temporary candidate refs. Retain the external backup under the agreed retention policy.
