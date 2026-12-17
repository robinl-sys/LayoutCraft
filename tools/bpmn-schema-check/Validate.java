// Validates files against the XML schemas of the standard with the JDK's own validator (no third-party code).
// Usage: java Validate.java <BPMN20.xsd> <file.bpmn>...
import java.io.File;
import javax.xml.XMLConstants;
import javax.xml.transform.stream.StreamSource;
import javax.xml.validation.Schema;
import javax.xml.validation.SchemaFactory;

public class Validate {
    public static void main(String[] args) throws Exception {
        Schema schema = SchemaFactory.newInstance(XMLConstants.W3C_XML_SCHEMA_NS_URI).newSchema(new File(args[0]));
        int bad = 0;
        for (int i = 1; i < args.length; i++) {
            String name = new File(args[i]).getName();
            try {
                schema.newValidator().validate(new StreamSource(new File(args[i])));
                System.out.println("valid   " + name);
            } catch (Exception e) {
                bad++;
                String message = String.valueOf(e.getMessage());
                System.out.println("INVALID " + name + ": " + message.substring(0, Math.min(300, message.length())));
            }
        }
        System.out.println(bad + " invalid");
        System.exit(bad == 0 ? 0 : 1);
    }
}
