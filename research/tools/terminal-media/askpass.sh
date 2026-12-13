#!/bin/sh
exec zenity --password --title="sudo password for emrac" --text="$1"
