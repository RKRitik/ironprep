# Lowest Common Ancestor of a Binary Tree

Given the root of a binary tree and two nodes `p` and `q`, find the lowest common ancestor
(LCA) of `p` and `q`.

**Nodes are passed as plain objects.** Compare nodes by value (`node.val === p.val`) rather
than by object reference.

For example, given:
- `root = [3,5,1,6,2,0,8,null,null,7,4]`
- `p = 5`, `q = 1`

The LCA is `3`. If `p = 5` and `q = 4`, the LCA is `5` (since a node counts as its own descendant).