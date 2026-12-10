# Sourced by the Dart scripts: sets $dart to the Dart program. DART_BIN wins, then `dart` on the
# PATH, then the newest SDK unpacked under ~/dart-sdk/<version>/dart-sdk.
dart=${DART_BIN:-$(command -v dart || true)}
if [[ -z $dart ]]; then
  dart=$(ls -d "$HOME"/dart-sdk/*/dart-sdk/bin/dart 2>/dev/null | sort -V | tail -1 || true)
fi
[[ -n $dart && -x $dart ]] || { echo "no Dart SDK: set DART_BIN to the dart program" >&2; exit 3; }
