{ writeShellApplication, python3, cacert }:
writeShellApplication {
  name = "curriculum-cohort-refresh";
  text = ''
    export SSL_CERT_FILE="${cacert}/etc/ssl/certs/ca-bundle.crt"
    exec "${python3}/bin/python3" -I -B ${./refresh.py} "''${CURRICULUM_TRACKING_CONFIG:?required}"
  '';
}
