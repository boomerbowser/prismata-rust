-- Writes every phrase VoiceOver speaks for a while, then asks for the next heading.
on run argv
  set out to item 1 of argv
  set lastSaid to ""
  tell application "VoiceOver"
    repeat with i from 1 to 1100
      try
        set p to content of last phrase
        if p is not lastSaid and p is not "" then
          set lastSaid to p
          do shell script "printf '%s\\n' " & quoted form of ("      VoiceOver: " & p) & " >> " & quoted form of out
        end if
      end try
      delay 0.02
    end repeat
    repeat with c in {"next heading", "previous heading"}
      try
        tell commander to perform command (contents of c)
        delay 1.2
        do shell script "printf '%s\\n' " & quoted form of ("-- " & c & ": " & (content of last phrase)) & " >> " & quoted form of out
      on error e
        do shell script "printf '%s\\n' " & quoted form of ("-- " & c & " failed: " & e) & " >> " & quoted form of out
      end try
    end repeat
  end tell
end run
