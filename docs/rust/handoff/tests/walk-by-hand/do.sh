#!/bin/bash
# do.sh <file|-> : run python commands in the walked session
D="${WK:?the folder of these files}"; rm -f $D/ans.txt; cat "${1:--}" > $D/c.tmp; mv $D/c.tmp $D/cmd.py
for i in $(seq 1 900); do [ -f $D/ans.txt ] && break; sleep 0.1; done; cat $D/ans.txt
