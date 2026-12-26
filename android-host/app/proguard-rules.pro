# The privileged process is started by name through app_process (Deskpal Starter).
-keep class com.laksa.deskpal.privileged.PrivilegedMain { public static void main(java.lang.String[]); }
