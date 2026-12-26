#include <math.h>
// filtro a stato variabile: m 0 passa basso, 1 passa banda
void svf(const double*x,const double*f,double q,int m,double*o,int n){double a=0,b=0;for(int i=0;i<n;i++){double g=tan(M_PI*fmin(f[i],20000)/48000),k=1/q,h=1/(1+g*(g+k)),v3=x[i]-b,v1=h*(a+g*v3),v2=b+g*v1;a=2*v1-a;b=2*v2-b;a=tanh(a*.5)*2;o[i]=m?v1*k:v2;}}
