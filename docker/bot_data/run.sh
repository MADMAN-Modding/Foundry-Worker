#!/usr/bin/env bash
# Written in [Amber](https://amber-lang.com/)
# version: 0.6.0-alpha
if [ -n "$ZSH_VERSION" ]; then
    EXEC_SHELL="zsh"
    IFS='.' read -A EXEC_SHELL_VERSION <<< "$ZSH_VERSION"
elif [ -n "$KSH_VERSION" ]; then
    EXEC_SHELL="ksh"
    __exec_shell_version="${.sh.version##*/}"
    IFS='.' read -a EXEC_SHELL_VERSION <<< "${__exec_shell_version%% *}"
else
    EXEC_SHELL="bash"
    EXEC_SHELL_VERSION=("${BASH_VERSINFO[0]}" "${BASH_VERSINFO[1]}" "${BASH_VERSINFO[2]}")
fi
# dir_exists(path: Text)
dir_exists__38_v0() {
    local path_7="${1}"
    [ -d "${path_7}" ]
    __status=$?
    ret_dir_exists38_v0="$(( __status == 0 ))"
    return 0
}

repo_name_3="Foundry-Worker"
work_dir_4="/app/data"
repo_dir_5="${work_dir_4}/${repo_name_3}"
dir_exists__38_v0 "${repo_dir_5}"
cloned_8="${ret_dir_exists38_v0}"
# Clone repository
if [ "$(( ! cloned_8 ))" != 0 ]; then
    echo "Repo not cloned, cloning now..."
    git clone https://github.com/MADMAN-Modding/${repo_name_3} ${repo_dir_5}
    __status=$?
    code_9="${__status}"
        if [ "$(( code_9 != 0 ))" != 0 ]; then
            echo "Failed to clone, exited with ${code_9}"
            exit "${code_9}"
        fi
    echo "Repo cloned."
else
    # Pull repository
    echo "Repo already cloned, pulling latest..."
    git -C ${repo_dir_5} pull
    __status=$?
    code_10="${__status}"
        if [ "$(( code_10 != 0 ))" != 0 ]; then
            echo "Failed to pull, exited with ${code_10}"
            exit "${code_10}"
        fi
    echo "Latest pulled."
fi
echo "Copying .env..."
# Copy from the work directory
cp ${work_dir_4}/.env ${repo_dir_5}/.env
__status=$?
code_11="${__status}"
    if [ "$(( code_11 != 0 ))" != 0 ]; then
        echo "Failed to copy .env, exited with ${code_11}"
        exit "${code_11}"
    fi
echo "Copied .env."
echo "Running bot, ensure .env is set correctly"
cd ${repo_dir_5}
__status=$?
# Run/build the bot
cargo run --release
__status=$?
code_12="${__status}"
    if [ "$(( code_12 != 0 ))" != 0 ]; then
        echo "Failed to run bot, exited with ${code_12}"
        exit "${code_12}"
    fi
