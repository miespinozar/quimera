#!/bin/sh
# Después de instalar: avisarle al sistema que hay un ícono y un acceso nuevos,
# para que aparezcan sin tener que cerrar sesión.
gtk-update-icon-cache -q -t -f /usr/share/icons/hicolor >/dev/null 2>&1 || true
update-desktop-database -q /usr/share/applications >/dev/null 2>&1 || true
exit 0
