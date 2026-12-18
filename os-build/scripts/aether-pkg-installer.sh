#!/usr/bin/env bash
set -euo pipefail

# Aether AI OS — First-Boot Optional Package Catalog Installer
# Reads ${AIOS_CATALOG_PATH:-/etc/aios/packages.json} (falling back to repo os-build/catalog/packages.json),
# applies optional user overrides from ~/.config/aios/catalog-overrides.json,
# validates package IDs strictly against ^[a-z0-9-]+$, and installs or dry-runs as JSON lines.

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_CATALOG="${SCRIPT_DIR}/../catalog/packages.json"
DEFAULT_SYSTEM_CATALOG="/etc/aios/packages.json"
OVERRIDES_PATH="${AIOS_CATALOG_OVERRIDES_PATH:-${HOME}/.config/aios/catalog-overrides.json}"

ACTION=""
INSTALL_IDS_RAW=""
DRY_RUN=false

usage() {
  cat <<'EOF'
Usage:
  aether-pkg-installer.sh --list
  aether-pkg-installer.sh --install <id1,id2,...> [--dry-run]

Options:
  --list               Print the resolved package catalog as JSON
  --install <ids>      Comma-separated list of package IDs to install
  --dry-run            Print exact planned commands as JSON lines without modifying host
  -h, --help           Show this help message

Environment:
  AIOS_CATALOG_PATH            Override catalog path (default: /etc/aios/packages.json or repo fallback)
  AIOS_CATALOG_OVERRIDES_PATH  Override user overrides path (default: ~/.config/aios/catalog-overrides.json)
EOF
}

while [[ $# -gt 0 ]]; do
  case "$1" in
    --list)
      [[ -z "$ACTION" ]] || { echo "error: specify only one of --list or --install" >&2; exit 2; }
      ACTION="list"
      shift
      ;;
    --install)
      [[ -z "$ACTION" ]] || { echo "error: specify only one of --list or --install" >&2; exit 2; }
      [[ $# -ge 2 ]] || { echo "error: --install requires a comma-separated list of IDs" >&2; exit 2; }
      ACTION="install"
      INSTALL_IDS_RAW="$2"
      shift 2
      ;;
    --dry-run)
      DRY_RUN=true
      shift
      ;;
    -h|--help)
      usage
      exit 0
      ;;
    *)
      echo "error: unknown argument '$1'" >&2
      usage >&2
      exit 2
      ;;
  esac
done

if [[ -z "$ACTION" ]]; then
  usage >&2
  exit 2
fi

if ! command -v jq >/dev/null 2>&1; then
  echo "error: jq is required but not installed" >&2
  exit 1
fi

resolve_catalog_path() {
  if [[ -n "${AIOS_CATALOG_PATH:-}" ]]; then
    if [[ ! -f "${AIOS_CATALOG_PATH}" ]]; then
      echo "error: AIOS_CATALOG_PATH not found: '${AIOS_CATALOG_PATH}'" >&2
      exit 1
    fi
    printf '%s\n' "${AIOS_CATALOG_PATH}"
    return 0
  fi

  if [[ -f "${DEFAULT_SYSTEM_CATALOG}" ]]; then
    printf '%s\n' "${DEFAULT_SYSTEM_CATALOG}"
    return 0
  fi

  if [[ -f "${REPO_CATALOG}" ]]; then
    printf '%s\n' "${REPO_CATALOG}"
    return 0
  fi

  echo "error: package catalog not found at '${DEFAULT_SYSTEM_CATALOG}' or '${REPO_CATALOG}'" >&2
  exit 1
}

CATALOG_PATH="$(resolve_catalog_path)"

if ! jq empty "${CATALOG_PATH}" >/dev/null 2>&1; then
  echo "error: invalid JSON in catalog '${CATALOG_PATH}'" >&2
  exit 1
fi

HAS_OVERRIDES=false
if [[ -f "${OVERRIDES_PATH}" ]]; then
  if ! jq empty "${OVERRIDES_PATH}" >/dev/null 2>&1; then
    echo "error: invalid JSON in overrides file '${OVERRIDES_PATH}'" >&2
    exit 1
  fi
  HAS_OVERRIDES=true
fi

# Resolve catalog JSON with any user overrides merged into matching package entries.
load_resolved_catalog() {
  if [[ "${HAS_OVERRIDES}" == "true" ]]; then
    jq --slurpfile ov "${OVERRIDES_PATH}" '
      ($ov[0] // {}) as $raw_ov |
      (if ($raw_ov | type) == "object" and (($raw_ov.packages // null) | type) == "object"
       then $raw_ov.packages else $raw_ov end) as $map |
      .packages |= map(
        . as $pkg |
        ($map[$pkg.id] // null) as $o |
        if $o == null then $pkg
        elif ($o | type) == "string" then ($pkg + {source: $o})
        elif ($o | type) == "object" then (
          $pkg
          + (if ($o.method // null) != null then {method: $o.method} else {} end)
          + (if ($o.source // null) != null then {source: $o.source} else {} end)
        )
        else $pkg
        end
      )
    ' "${CATALOG_PATH}"
  else
    jq '.' "${CATALOG_PATH}"
  fi
}

if [[ "${ACTION}" == "list" ]]; then
  load_resolved_catalog
  exit 0
fi

# Parse and strictly validate all package IDs before executing anything.
if [[ -z "${INSTALL_IDS_RAW}" ]]; then
  echo "error: --install list cannot be empty" >&2
  exit 2
fi

IFS=',' read -r -a RAW_IDS <<< "${INSTALL_IDS_RAW}"
declare -a PACKAGE_IDS=()
declare -A SEEN_IDS=()

for pkg_id in "${RAW_IDS[@]}"; do
  if [[ -z "${pkg_id}" ]]; then
    echo "error: empty package ID in --install list '${INSTALL_IDS_RAW}'" >&2
    exit 2
  fi
  if [[ ! "${pkg_id}" =~ ^[a-z0-9-]+$ ]]; then
    echo "error: invalid package ID '${pkg_id}' (must match ^[a-z0-9-]+$)" >&2
    exit 2
  fi
  if [[ -z "${SEEN_IDS[$pkg_id]:-}" ]]; then
    SEEN_IDS["$pkg_id"]=1
    PACKAGE_IDS+=("$pkg_id")
  fi
done

RESOLVED_CATALOG="$(load_resolved_catalog)"

# Verify every requested ID exists and has a valid method/source before running any step.
for pkg_id in "${PACKAGE_IDS[@]}"; do
  pkg_json="$(printf '%s\n' "${RESOLVED_CATALOG}" | jq -c --arg id "${pkg_id}" '.packages[] | select(.id == $id)')"
  if [[ -z "${pkg_json}" ]]; then
    echo "error: unknown package ID '${pkg_id}'" >&2
    exit 1
  fi
  pkg_method="$(printf '%s\n' "${pkg_json}" | jq -r '.method')"
  pkg_source="$(printf '%s\n' "${pkg_json}" | jq -r '.source')"
  case "${pkg_method}" in
    apt|npm_global|pip_venv|curl_script|deb_url|docker_image|appimage|custom_url) ;;
    *)
      echo "error: unsupported install method '${pkg_method}' for '${pkg_id}'" >&2
      exit 1
      ;;
  esac
  if [[ -z "${pkg_source}" || "${pkg_source}" == "null" ]]; then
    echo "error: empty source for '${pkg_id}'" >&2
    exit 1
  fi
done

export DEBIAN_FRONTEND=noninteractive

SUDO_PREFIX=()
if [[ "${EUID}" -ne 0 ]]; then
  SUDO_PREFIX=(sudo -n)
fi

APT_UPDATED=false
declare -a PLANNED_CMDS=()

format_cmd() {
  local out=""
  local arg
  local safe_re='^[a-zA-Z0-9_./:=@?%&+-]+$'
  for arg in "$@"; do
    if [[ "${arg}" =~ ${safe_re} ]]; then
      out+="${out:+ }${arg}"
    else
      out+="${out:+ }$(printf '%q' "${arg}")"
    fi
  done
  printf '%s\n' "${out}"
}

run_step() {
  if [[ "${DRY_RUN}" == "true" ]]; then
    PLANNED_CMDS+=("$(format_cmd "$@")")
    return 0
  fi
  "$@"
}

ensure_safe_token() {
  local value="$1"
  local label="$2"
  local unsafe_re='[[:space:];|&$`'\''"\\<>()]'
  if [[ "${value}" =~ ${unsafe_re} ]]; then
    echo "error: unsafe characters in ${label}: '${value}'" >&2
    return 1
  fi
}

ensure_safe_url() {
  local value="$1"
  local label="$2"
  local url_re='^(https?://|override://)[^[:space:];|$`'\''"\\<>()]+$'
  if [[ ! "${value}" =~ ${url_re} ]]; then
    echo "error: invalid or unsafe ${label}: '${value}'" >&2
    return 1
  fi
}

ensure_apt_updated() {
  if [[ "${APT_UPDATED}" == "false" ]]; then
    run_step "${SUDO_PREFIX[@]+"${SUDO_PREFIX[@]}"}" apt-get update || return $?
    APT_UPDATED=true
  fi
}

handle_apt() {
  local source="$1"
  ensure_safe_token "${source}" "apt package" || return 1
  ensure_apt_updated || return $?
  run_step "${SUDO_PREFIX[@]+"${SUDO_PREFIX[@]}"}" apt-get install -y "${source}"
}

handle_npm_global() {
  local source="$1"
  ensure_safe_token "${source}" "npm package" || return 1
  run_step "${SUDO_PREFIX[@]+"${SUDO_PREFIX[@]}"}" npm install -g --no-fund --no-audit "${source}"
}

handle_pip_venv() {
  local pkg_id="$1"
  local source="$2"
  local venv_dir="${HOME}/.local/share/aios/venvs/${pkg_id}"
  ensure_safe_token "${source}" "pip package" || return 1
  run_step mkdir -p "${HOME}/.local/share/aios/venvs" || return $?
  run_step python3 -m venv "${venv_dir}" || return $?
  run_step "${venv_dir}/bin/pip" install --upgrade pip || return $?
  run_step "${venv_dir}/bin/pip" install "${source}"
}

handle_curl_script() {
  local pkg_id="$1"
  local source="$2"
  local tmp_script="/tmp/aios-pkg-${pkg_id}.sh"
  ensure_safe_url "${source}" "script URL" || return 1
  run_step curl -fsSL --proto =https --tlsv1.2 -o "${tmp_script}" "${source}" || return $?
  run_step bash "${tmp_script}" || return $?
  run_step rm -f "${tmp_script}"
}

handle_deb_url() {
  local pkg_id="$1"
  local source="$2"
  local tmp_deb="/tmp/aios-pkg-${pkg_id}.deb"
  ensure_safe_url "${source}" "deb URL" || return 1
  ensure_apt_updated || return $?
  run_step curl -fsSL --proto =https --tlsv1.2 -o "${tmp_deb}" "${source}" || return $?
  run_step "${SUDO_PREFIX[@]+"${SUDO_PREFIX[@]}"}" apt-get install -y "${tmp_deb}" || return $?
  run_step rm -f "${tmp_deb}"
}

handle_docker_image() {
  local source="$1"
  ensure_safe_token "${source}" "docker image" || return 1
  run_step "${SUDO_PREFIX[@]+"${SUDO_PREFIX[@]}"}" docker pull "${source}"
}

handle_appimage() {
  local pkg_id="$1"
  local source="$2"
  local appimage_dir="${HOME}/.local/share/aios/appimages"
  local bin_dir="${HOME}/.local/bin"
  local target_file="${appimage_dir}/${pkg_id}.AppImage"
  ensure_safe_url "${source}" "AppImage URL" || return 1
  run_step mkdir -p "${appimage_dir}" "${bin_dir}" || return $?
  run_step curl -fsSL --proto =https --tlsv1.2 -o "${target_file}" "${source}" || return $?
  run_step chmod 0755 "${target_file}" || return $?
  run_step ln -sf "${target_file}" "${bin_dir}/${pkg_id}"
}

handle_custom_url() {
  local pkg_id="$1"
  local source="$2"
  ensure_safe_url "${source}" "custom URL" || return 1

  if [[ "${source}" == override://* ]]; then
    return 10
  elif [[ "${source}" =~ ^https?://github\.com/[^/]+/[^/]+/?$ || "${source}" == *.git ]]; then
    local src_root="${HOME}/.local/share/aios/src"
    local repo_dir="${src_root}/${pkg_id}"
    run_step mkdir -p "${src_root}" || return $?
    if [[ "${DRY_RUN}" == "false" && -d "${repo_dir}/.git" ]]; then
      run_step git -C "${repo_dir}" pull --ff-only
    else
      run_step git clone --depth 1 "${source}" "${repo_dir}"
    fi
  elif [[ "${source}" == *.zip ]]; then
    local dl_dir="${HOME}/.local/share/aios/packages/${pkg_id}"
    local bin_dir="${HOME}/.local/bin"
    local tmp_zip="/tmp/aios-pkg-${pkg_id}.zip"
    run_step mkdir -p "${dl_dir}" "${bin_dir}" || return $?
    run_step curl -fsSL --proto =https --tlsv1.2 -o "${tmp_zip}" "${source}" || return $?
    run_step unzip -qo "${tmp_zip}" -d "${dl_dir}" || return $?
    run_step rm -f "${tmp_zip}" || return $?
    if [[ "${DRY_RUN}" == "false" ]]; then
      while IFS= read -r -d '' exe; do
        chmod 0755 "${exe}"
        ln -sf "${exe}" "${bin_dir}/$(basename "${exe}")"
      done < <(find "${dl_dir}" -type f -executable -print0)
    fi
  elif [[ "${source}" == *.deb ]]; then
    handle_deb_url "${pkg_id}" "${source}"
  elif [[ "${source}" == *.AppImage || "${source}" == *.appimage ]]; then
    handle_appimage "${pkg_id}" "${source}"
  elif [[ "${source}" == *.sh || "${source}" == */install || "${source}" == */install.sh ]]; then
    handle_curl_script "${pkg_id}" "${source}"
  else
    local dl_dir="${HOME}/.local/share/aios/downloads"
    local target_file="${dl_dir}/${pkg_id}"
    run_step mkdir -p "${dl_dir}" || return $?
    run_step curl -fsSL --proto =https --tlsv1.2 -o "${target_file}" "${source}" || return $?
    run_step chmod 0755 "${target_file}"
  fi
}

emit_json_line() {
  local pkg_id="$1"
  local pkg_name="$2"
  local pkg_cat="$3"
  local pkg_method="$4"
  local pkg_source="$5"
  local status="$6"
  local message="$7"

  local cmds_json="[]"
  if [[ ${#PLANNED_CMDS[@]} -gt 0 ]]; then
    cmds_json="$(printf '%s\n' "${PLANNED_CMDS[@]}" | jq -R . | jq -s .)"
  fi

  jq -nc \
    --arg id "${pkg_id}" \
    --arg name "${pkg_name}" \
    --arg category "${pkg_cat}" \
    --arg method "${pkg_method}" \
    --arg source "${pkg_source}" \
    --arg status "${status}" \
    --arg message "${message}" \
    --argjson dry_run "${DRY_RUN}" \
    --argjson commands "${cmds_json}" \
    'if $message == "" then
      {id: $id, name: $name, category: $category, method: $method, source: $source, status: $status, dry_run: $dry_run, commands: $commands}
     else
      {id: $id, name: $name, category: $category, method: $method, source: $source, status: $status, message: $message, dry_run: $dry_run, commands: $commands}
     end'
}

OVERALL_RC=0

for pkg_id in "${PACKAGE_IDS[@]}"; do
  pkg_json="$(printf '%s\n' "${RESOLVED_CATALOG}" | jq -c --arg id "${pkg_id}" '.packages[] | select(.id == $id)')"
  pkg_name="$(printf '%s\n' "${pkg_json}" | jq -r '.name')"
  pkg_cat="$(printf '%s\n' "${pkg_json}" | jq -r '.category')"
  pkg_method="$(printf '%s\n' "${pkg_json}" | jq -r '.method')"
  pkg_source="$(printf '%s\n' "${pkg_json}" | jq -r '.source')"

  PLANNED_CMDS=()
  rc=0

  case "${pkg_method}" in
    apt)          handle_apt "${pkg_source}" || rc=$? ;;
    npm_global)   handle_npm_global "${pkg_source}" || rc=$? ;;
    pip_venv)     handle_pip_venv "${pkg_id}" "${pkg_source}" || rc=$? ;;
    curl_script)  handle_curl_script "${pkg_id}" "${pkg_source}" || rc=$? ;;
    deb_url)      handle_deb_url "${pkg_id}" "${pkg_source}" || rc=$? ;;
    docker_image) handle_docker_image "${pkg_source}" || rc=$? ;;
    appimage)     handle_appimage "${pkg_id}" "${pkg_source}" || rc=$? ;;
    custom_url)   handle_custom_url "${pkg_id}" "${pkg_source}" || rc=$? ;;
  esac

  if [[ "${rc}" -eq 10 ]]; then
    msg="Private package '${pkg_id}' requires an override URL in '${OVERRIDES_PATH}'"
    if [[ "${DRY_RUN}" == "true" ]]; then
      emit_json_line "${pkg_id}" "${pkg_name}" "${pkg_cat}" "${pkg_method}" "${pkg_source}" "override_required" "${msg}"
    else
      echo "error: ${msg}" >&2
    fi
    OVERALL_RC=1
  elif [[ "${rc}" -ne 0 ]]; then
    if [[ "${DRY_RUN}" == "true" ]]; then
      emit_json_line "${pkg_id}" "${pkg_name}" "${pkg_cat}" "${pkg_method}" "${pkg_source}" "error" "Failed to plan install for '${pkg_id}'"
    else
      echo "error: installation failed for '${pkg_id}' (exit ${rc})" >&2
    fi
    OVERALL_RC=1
  else
    if [[ "${DRY_RUN}" == "true" ]]; then
      emit_json_line "${pkg_id}" "${pkg_name}" "${pkg_cat}" "${pkg_method}" "${pkg_source}" "planned" ""
    else
      emit_json_line "${pkg_id}" "${pkg_name}" "${pkg_cat}" "${pkg_method}" "${pkg_source}" "installed" ""
    fi
  fi
done

exit "${OVERALL_RC}"
