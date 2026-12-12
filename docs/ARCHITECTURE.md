# Architecture

Xi-owned facades in xi/; exact original engine in vendor/nautilus. Re-export native types, extend selectively, replace inherited implementations only when justified. No cosmetic upstream rename. Future upstream replacement is an explicit version change; maintain necessary patches separately. See XI_PROGRESSIVE_REPLACEMENT.md.
