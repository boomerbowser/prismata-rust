-- Writes down each phrase that VoiceOver speaks while the window walks through
-- itself, and then takes VoiceOver's own cursor over it. For voiceover.sh.
on writeDown(theWords, theFile)
	do shell script "printf '%s\\n' " & quoted form of theWords & " >> " & quoted form of theFile
end writeDown

-- With the window gone VoiceOver reads whatever else is on the screen, and that
-- is nobody's business.
on stopUnless(theProcess)
	do shell script "test \"$(lsappinfo info -only pid \"$(lsappinfo front)\" | tr -dc 0-9)\" = " & theProcess
end stopUnless

on run argv
	set theFile to item 1 of argv
	set theProcess to item 2 of argv
	set lastSaid to ""
	set stopAt to (current date) + 43
	repeat while (current date) < stopAt
		stopUnless(theProcess)
		try
			tell application "VoiceOver" to set nowSaid to content of last phrase
			if nowSaid is not lastSaid and nowSaid is not "" then
				set lastSaid to nowSaid
				writeDown("   " & nowSaid, theFile)
			end if
		end try
		delay 0.02
	end repeat
	repeat with theWay in {"left", "right", "right", "right", "right", "right"}
		stopUnless(theProcess)
		try
			if (contents of theWay) is "left" then
				tell application "VoiceOver" to tell vo cursor to move left
			else
				tell application "VoiceOver" to tell vo cursor to move right
			end if
			delay 1.8
			tell application "VoiceOver" to set nowSaid to content of last phrase
			writeDown("   (" & theWay & ") " & nowSaid, theFile)
		on error theError
			writeDown("   (" & theWay & ") could not: " & theError, theFile)
		end try
	end repeat
end run
