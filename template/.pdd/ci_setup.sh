# What the tests of this project need in CI. This file is yours: write the commands here, and pdd never changes them.
#
# CI runs it before the gates, in the same shell, so a variable that you export here reaches them. The computer is new each time, with
# git, Python, Node and Rust on it. GitHub has Ubuntu, and GitLab has Debian. For example:
#
#   npm install --global pnpm@10
#   python3 -m pip install --requirement requirements-dev.txt
